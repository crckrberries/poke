# Poke

Poke is a small program that lets you send notifications to your friends. 
While the protocol is flexible enough for other use-cases, this repository contains only the server, a basic daemon that sends desktop notifications, and a CLI tool for sending messages.

# Installation

Clone the repository, and then run:
```bash
cargo install --path poke-server # for the server
cargo install --path poke-daemon # for the daemon (poked)
cargo install --path poke-cli # for the CLI (poke)
```

# Usage

## Client (CLI and daemon)
You must configure Poke with a server address before using it. In `config.toml` (`~/Library/Application Support/poke/config.toml` on OSX, `~/.config/poke/config.toml` on Linux):
```toml
server = "<your server's address here>"
```
Afterwards, run `poke register`, and enter your username. This will generate `creds.toml` in the config path, containing your username and token. Keep this safe! You will not be able to log into your account otherwise.

You can now run `poked`, which connects to the server specified in `config.toml` and listens for messages, sending a desktop notification when it receives one. It will automatically reconnect if the connection is lost.

You can do `poke list` to list everyone who's currently connected, and `poke send <recipients> <message>` to send someone a message, where `<recipients>` is a comma-delimited list of usernames. You can also put `@all` in the recipient field to send it to everyone.

If you wish to de-register your account, run `poke deregister`. After confirming, your account will be removed from the server and `creds.toml` will be deleted.

## Server
Poke uses port `61601` for communication. Make sure it's accessible from wherever you intend to use Poke from.

### Configuration
Nothing needs to be configured by default; the steps below are only if you wish to enable push notifications via Firebase Cloud Messaging.
In `<config>/poke-server/config.toml`, specify the following:
```toml
[fcm]
enabled = true
key_path = "/path/to/service_account.json"
fcm_project = "<your firebase project>"
```

// TODO: maybe update this with information on how you set those things up later 

