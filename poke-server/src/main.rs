use std::{
    collections::HashSet,
    io::{BufRead, BufReader, Write},
    net::TcpListener,
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};

use poke_common::{
    auth::Intent,
    comm::{ClientPacket, QueryResponse, ServerPacket},
    message::Message,
};

use crate::{
    config::Config,
    fcm::{
        auth::FcmAuth,
        info::{FcmInfo, FcmState},
        push,
    },
    server::{Client, broadcast, broadcast_to},
    user::UserRegistry,
};

mod config;
mod fcm;
mod server;
mod user;
mod verify;

struct ServerState {
    clients: Mutex<Vec<Client>>,
    registry: Mutex<UserRegistry>,
    fcm: Mutex<Option<FcmState>>,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let config = Config::read_from_disk()?;

    let listener = TcpListener::bind("0.0.0.0:61601")?;

    let server_state = Arc::new(ServerState {
        clients: Mutex::new(Vec::new()),
        registry: Mutex::new(
            UserRegistry::read_from_disk()
                .unwrap()
                .unwrap_or_else(UserRegistry::new),
        ),

        fcm: if let Some(fcm_config) = config.and_then(|c| c.fcm)
            && fcm_config.enabled
        {
            let auth = FcmAuth::new(&fcm_config.key_path)?;
            let info = FcmInfo {
                project: fcm_config.fcm_project,
                token: auth.get_token()?,
            };

            Mutex::new(Some(FcmState { info, auth }))
        } else {
            Mutex::new(None)
        },
    });

    let heartbeat_server_state = server_state.clone();

    thread::spawn(move || {
        heartbeat(heartbeat_server_state);
    });

    for incoming in listener.incoming() {
        let mut stream = incoming?;
        let thread_state = server_state.clone();

        thread::spawn(move || {
            let mut registered = thread_state.registry.lock().unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());

            let auth = match verify::verify(&mut registered, &mut stream, &mut reader) {
                Ok(a) => a,
                Err(e) => {
                    eprintln!("auth failed: {:?}", e);
                    return;
                }
            };

            drop(registered);

            let mut client = Client {
                username: auth.username,
                stream: stream.try_clone().unwrap(),
            };

            match auth.intent {
                Intent::ReceiveBroadcast => {
                    let mut clients = thread_state.clients.lock().unwrap();

                    clients.push(client.clone());
                }

                _ => (),
            }

            for packet_data in reader.split(0x00) {
                let packet: ClientPacket =
                    match postcard::from_bytes_cobs(&mut packet_data.unwrap()) {
                        Ok(p) => p,
                        Err(e) => {
                            eprintln!("packet deserialization error: {:?}", e);
                            return;
                        }
                    };

                handle_packet(&thread_state, &mut client, packet);
            }
        });
    }

    Ok(())
}

fn handle_packet(thread_state: &Arc<ServerState>, client: &mut Client, packet: ClientPacket) {
    match packet {
        ClientPacket::Message(recipients, content) => {
            let message = Message {
                sender: client.username.clone(),
                recipients,
                content,
            };

            let mut clients = thread_state.clients.lock().unwrap();
            match message.recipients.clone() {
                poke_common::message::Recipients::All => {
                    if let Err(e) = broadcast(&mut clients, ServerPacket::Message(message.clone()))
                    {
                        eprintln!(
                            "broadcast error for user {}: {:?}",
                            client.username.clone(),
                            e
                        );
                    };

                    if let Some(fcm) = &mut *thread_state.fcm.lock().unwrap() {
                        let user_registry = thread_state.registry.lock().unwrap();
                        let push_list: Vec<&String> = user_registry
                            .users
                            .values()
                            .filter_map(|u| u.fid.as_ref())
                            .collect();

                        if let Err(e) =
                            push::push_to(push_list, &message.sender, &message.content, fcm)
                        {
                            eprintln!("push error from user {}: {:?}", client.username.clone(), e);
                        };
                    }
                }

                poke_common::message::Recipients::List(recipients) => {
                    if let Err(e) = broadcast_to(
                        &recipients,
                        &mut clients,
                        ServerPacket::Message(message.clone()),
                    ) {
                        eprintln!(
                            "broadcast error for user {}: {:?}",
                            client.username.clone(),
                            e
                        );
                    };

                    if let Some(fcm) = &mut *thread_state.fcm.lock().unwrap() {
                        let user_registry = thread_state.registry.lock().unwrap();
                        let push_list: Vec<&String> = user_registry
                            .users
                            .iter()
                            .filter(|(n, _)| recipients.contains(n))
                            .filter_map(|(_, u)| u.fid.as_ref())
                            .collect();

                        if let Err(e) =
                            push::push_to(push_list, &message.sender, &message.content, fcm)
                        {
                            eprintln!("push error from user {}: {:?}", client.username.clone(), e);
                        }
                    };
                }
            }
        }

        ClientPacket::Query(query) => match query {
            poke_common::comm::Query::ListClients => {
                let clients = thread_state.clients.lock().unwrap();

                let mut seen = HashSet::new();
                clients.iter().for_each(|c| {
                    seen.insert(c.username.clone());
                });

                if thread_state.fcm.lock().unwrap().is_some() {
                    let user_registry = thread_state.registry.lock().unwrap();
                    user_registry
                        .users
                        .iter()
                        .filter(|(_, u)| u.fid.is_some())
                        .for_each(|(n, _)| {
                            seen.insert(n.to_string());
                        });
                }
                client
                    .stream
                    .write_all(
                        &postcard::to_allocvec_cobs(&QueryResponse::Clients(
                            seen.into_iter().collect(),
                        ))
                        .unwrap(),
                    )
                    .unwrap();
            }
        },

        ClientPacket::Deregister => {
            let user_registry = &mut thread_state.registry.lock().unwrap();
            user_registry.users.remove(&client.username);
            user_registry.write_to_disk().unwrap();
            client.stream.shutdown(std::net::Shutdown::Both).unwrap();
        }
        ClientPacket::FcmFid(fid) => {
            let user_registry = &mut thread_state.registry.lock().unwrap();
            if let Some(user) = user_registry.users.get_mut(&client.username) {
                user.fid = Some(fid);
                user_registry.write_to_disk().unwrap();
            }
        }
    }
}

fn heartbeat(server_state: Arc<ServerState>) {
    loop {
        let mut clients = server_state.clients.lock().unwrap();

        broadcast(&mut clients, ServerPacket::Heartbeat).unwrap();

        drop(clients);

        // TODO check if this keeps the tcp connection alive
        thread::sleep(Duration::from_secs(15));
    }
}
