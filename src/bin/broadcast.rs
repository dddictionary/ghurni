use anyhow::Context;
use ghurni::*;
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    io::{BufRead, StdoutLock, Write},
};

#[derive(Debug, Deserialize, Serialize, Clone)]
#[serde(rename_all = "snake_case")]
#[serde(tag = "type")]
enum Payload {
    Broadcast {
        message: usize,
    },
    BroadcastOk,
    Read,
    ReadOk {
        messages: Vec<usize>,
    },
    Topology {
        topology: HashMap<String, Vec<String>>,
    },
    TopologyOk,
}
// soon to be turned into a trait so we can define different process methods per node type
struct BroadcastNode {
    id: usize,
    messages: Vec<usize>,
    topology: HashMap<String, Vec<String>>,
}

impl Node<(), Payload> for BroadcastNode {
    fn from_init(_state: (), _init: Init) -> anyhow::Result<Self>
    where
        Self: Sized,
    {
        Ok(BroadcastNode {
            id: 0,
            messages: Vec::new(),
            topology: HashMap::new(),
        })
    }

    fn process(&mut self, msg: Message<Payload>, output: &mut StdoutLock) -> anyhow::Result<()> {
        // parse the input as message whose message/body is Echo::Payload or something.

        // if the type is "echo", construct a message with the src/dest swapped,
        // and body has payload EchoOk with the string being the echo string we just got.
        let mut reply = msg.into_reply(Some(&mut self.id));
        match reply.body.payload {
            Payload::Broadcast { message } => {
                self.messages.push(message);
                reply.body.payload = Payload::BroadcastOk;
                reply.send(output)?;
            }
            Payload::BroadcastOk => {
                // same thing, we never really expect to get an echo ok cause we are not the
                // maelstrom servers
                anyhow::bail!("We aren't the malestrom servers so we shouldn't be getting this!")
            }
            Payload::Read => {
                reply.body.payload = Payload::ReadOk {
                    messages: self.messages.clone(),
                };
                reply.send(output)?;
            }
            Payload::ReadOk { messages: _ } => {
                // same thing, we never really expect to get an echo ok cause we are not the
                // maelstrom servers
                anyhow::bail!("We aren't the malestrom servers so we shouldn't be getting this!")
            }

            Payload::Topology { topology } => {
                self.topology = topology;
                reply.body.payload = Payload::TopologyOk;
                reply.send(output)?;
            }
            Payload::TopologyOk => {
                anyhow::bail!("We aren't the malestrom servers so we shouldn't be getting this!")
            }
        };

        serde_json::to_writer(&mut *output, &reply)?;
        output.write_all(b"\n")?;
        Ok(())
    }
}

fn main() -> anyhow::Result<()> {
    let stdin = std::io::stdin().lock();
    let mut stdin = stdin.lines();
    let mut stdout = std::io::stdout().lock();

    // read and handle the init here before we start taking messages
    let init_msg: Message<InitPayload> = serde_json::from_str(
        &stdin
            .next()
            .expect("didn't get an init message")
            .context("first mesasge needs to be init")?,
    )?;

    let InitPayload::Init(init) = init_msg.body.payload else {
        anyhow::bail!("First msg needs to be init");
    };

    // now we need to reply to our init
    let reply = Message {
        src: init_msg.dst,
        dst: init_msg.src,
        body: Body {
            payload: InitPayload::InitOk,
            msg_id: Some(0),
            in_reply_to: init_msg.body.msg_id,
        },
    };

    serde_json::to_writer(&mut stdout, &reply)?;
    stdout.write_all(b"\n")?;
    stdout.flush()?;

    let mut state = BroadcastNode::from_init((), init)?;
    for input in stdin {
        let input: Message<Payload> = serde_json::from_str(&input?.to_string()).expect("");
        state.process(input, &mut stdout)?;
    }

    Ok(())
}
