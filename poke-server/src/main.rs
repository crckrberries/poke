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
    config::Config,
    error::walk_err,
    message::Message,
};

use crate::{
    config::ServerConfig,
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

fn main() {
    if let Err(e) = run() {
        walk_err(&*e, true, |e, first| {
            if first {
                eprintln!("{e}")
            } else {
                eprintln!("from: {e}")
            }
        });
        std::process::exit(1)
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let config = ServerConfig::read_from_disk()?;

    let listener = TcpListener::bind("0.0.0.0:61601")?;

    let server_state = Arc::new(ServerState {
        clients: Mutex::new(Vec::new()),
        registry: Mutex::new(UserRegistry::read_from_disk()?.unwrap_or_else(UserRegistry::new)),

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
        if let Err(e) = heartbeat(heartbeat_server_state) {
	        walk_err(&*e, true, |e, first| {
	            if first {
	                eprintln!("{e}")
	            } else {
	                eprintln!("from: {e}")
	            }
	        });
        };
    });

    for incoming in listener.incoming() {
        let mut stream = incoming?;
        let thread_state = server_state.clone();

        thread::spawn(move || {
            if let Err(e) = (move || -> Result<(), Box<dyn std::error::Error>> {
                let mut registered = thread_state.registry.lock().unwrap();
                let mut reader = BufReader::new(stream.try_clone()?);

                let auth = verify::verify(&mut registered, &mut stream, &mut reader)?;

                drop(registered);

                let mut client = Client {
                    username: auth.username,
                    stream: stream.try_clone()?,
                };

                match auth.intent {
                    Intent::ReceiveBroadcast => {
                        let mut clients = thread_state.clients.lock().unwrap();

                        clients.push(client.clone());
                    }

                    _ => (),
                }

                for packet_data in reader.split(0x00) {
                    let packet: ClientPacket = postcard::from_bytes_cobs(&mut packet_data?)?;

                    handle_packet(&thread_state, &mut client, packet)?;
                }

                Ok(())
            })() {
		        walk_err(&*e, true, |e, first| {
		            if first {
		                eprintln!("{e}")
		            } else {
		                eprintln!("from: {e}")
		            }
		        });
            }
        });
    }

    Ok(())
}

fn handle_packet(
    thread_state: &Arc<ServerState>,
    client: &mut Client,
    packet: ClientPacket,
) -> Result<(), Box<dyn std::error::Error>> {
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
                    broadcast(&mut clients, ServerPacket::Message(message.clone()))?;

                    if let Some(fcm) = &mut *thread_state.fcm.lock().unwrap() {
                        let user_registry = thread_state.registry.lock().unwrap();
                        let push_list: Vec<&String> = user_registry
                            .users
                            .values()
                            .filter_map(|u| u.fid.as_ref())
                            .collect();

                        push::push_to(push_list, &message.sender, &message.content, fcm)?;
                    }
                }

                poke_common::message::Recipients::List(recipients) => {
                    broadcast_to(
                        &recipients,
                        &mut clients,
                        ServerPacket::Message(message.clone()),
                    )?;

                    if let Some(fcm) = &mut *thread_state.fcm.lock().unwrap() {
                        let user_registry = thread_state.registry.lock().unwrap();
                        let push_list: Vec<&String> = user_registry
                            .users
                            .iter()
                            .filter(|(n, _)| recipients.contains(n))
                            .filter_map(|(_, u)| u.fid.as_ref())
                            .collect();

                        push::push_to(push_list, &message.sender, &message.content, fcm)?;
                    };
                }
            }
        }

        ClientPacket::Query(query) => {
            match query {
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
                    client.stream.write_all(&postcard::to_allocvec_cobs(
                        &QueryResponse::Clients(seen.into_iter().collect()),
                    )?)?;
                }
            }
        }

        ClientPacket::Deregister => {
            let user_registry = &mut thread_state.registry.lock().unwrap();
            user_registry.users.remove(&client.username);
            user_registry.write_tmp()?;
            user_registry.move_tmp()?;
            client.stream.shutdown(std::net::Shutdown::Both)?;
        }
        ClientPacket::FcmFid(fid) => {
            let user_registry = &mut thread_state.registry.lock().unwrap();
            if let Some(user) = user_registry.users.get_mut(&client.username) {
                user.fid = Some(fid);
                user_registry.write_tmp()?;
                user_registry.move_tmp()?;
            }
        }
    }

    Ok(())
}

fn heartbeat(server_state: Arc<ServerState>) -> Result<(), Box<dyn std::error::Error>> {
    loop {
        let mut clients = server_state.clients.lock().unwrap();

        broadcast(&mut clients, ServerPacket::Heartbeat)?;

        drop(clients);

        // TODO check if this keeps the tcp connection alive
        thread::sleep(Duration::from_secs(15));
    }
}
