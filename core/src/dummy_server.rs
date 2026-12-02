//! Client-embedded local dummy server with `Transport` abstraction.
//!
//! During prototype / single-player / bot testing, `LocalDummyTransport` runs
//! in-memory (with optional simulated latency). When switching to real
//! multiplayer, swap the transport implementation to a WebSocket adapter
//! without changing game simulation logic.

use std::collections::VecDeque;

use crate::game::{GameConfig, GameState, PlayerInput};

#[derive(Debug, Clone, PartialEq)]
pub enum ClientMessage {
    Input { entity_id: u32, input: PlayerInput },
}

#[derive(Debug, Clone, PartialEq)]
pub enum ServerMessage {
    TickAck { tick: u64, entity_count: usize },
}

/// Network transport abstraction (`send` / receive polling).
pub trait Transport<Outgoing, Incoming> {
    fn send(&mut self, msg: Outgoing);
    fn poll_incoming(&mut self) -> Vec<Incoming>;
}

#[derive(Debug, Clone)]
struct DelayedEnvelope<T> {
    deliver_at_sec: f32,
    payload: T,
}

/// In-memory transport for local dummy server execution.
/// Supports optional one-way latency simulation for testing netcode behavior.
#[derive(Debug, Clone)]
pub struct LocalDummyTransport<Outgoing, Incoming> {
    now_sec: f32,
    latency_sec: f32,
    outbound: VecDeque<DelayedEnvelope<Outgoing>>,
    inbound: VecDeque<DelayedEnvelope<Incoming>>,
}

impl<Outgoing, Incoming> LocalDummyTransport<Outgoing, Incoming> {
    pub fn new(latency_ms: f32) -> Self {
        Self {
            now_sec: 0.0,
            latency_sec: (latency_ms.max(0.0)) * 0.001,
            outbound: VecDeque::new(),
            inbound: VecDeque::new(),
        }
    }

    pub fn advance_clock(&mut self, dt_sec: f32) {
        self.now_sec += dt_sec.max(0.0);
    }

    /// Server-side drain of messages sent by the client whose simulated delay elapsed.
    pub fn drain_ready_outbound(&mut self) -> Vec<Outgoing> {
        let mut ready = Vec::new();
        while let Some(front) = self.outbound.front() {
            if front.deliver_at_sec <= self.now_sec {
                if let Some(env) = self.outbound.pop_front() {
                    ready.push(env.payload);
                }
            } else {
                break;
            }
        }
        ready
    }

    /// Server-side push of a response message back to the client.
    pub fn push_inbound(&mut self, msg: Incoming) {
        self.inbound.push_back(DelayedEnvelope {
            deliver_at_sec: self.now_sec + self.latency_sec,
            payload: msg,
        });
    }
}

impl<Outgoing, Incoming> Transport<Outgoing, Incoming>
    for LocalDummyTransport<Outgoing, Incoming>
{
    fn send(&mut self, msg: Outgoing) {
        self.outbound.push_back(DelayedEnvelope {
            deliver_at_sec: self.now_sec + self.latency_sec,
            payload: msg,
        });
    }

    fn poll_incoming(&mut self) -> Vec<Incoming> {
        let mut ready = Vec::new();
        while let Some(front) = self.inbound.front() {
            if front.deliver_at_sec <= self.now_sec {
                if let Some(env) = self.inbound.pop_front() {
                    ready.push(env.payload);
                }
            } else {
                break;
            }
        }
        ready
    }
}

/// Authoritative game loop running locally inside the client.
pub struct DummyServer {
    pub state: GameState,
    pub transport: LocalDummyTransport<ClientMessage, ServerMessage>,
}

impl DummyServer {
    pub fn new(config: GameConfig, simulated_latency_ms: f32) -> Self {
        Self {
            state: GameState::new(config),
            transport: LocalDummyTransport::new(simulated_latency_ms),
        }
    }

    pub fn send_client_input(&mut self, entity_id: u32, input: PlayerInput) {
        self.transport
            .send(ClientMessage::Input { entity_id, input });
    }

    pub fn tick(&mut self, dt_sec: f32) {
        self.transport.advance_clock(dt_sec);

        for msg in self.transport.drain_ready_outbound() {
            match msg {
                ClientMessage::Input { entity_id, input } => {
                    self.state.apply_input(entity_id, input);
                }
            }
        }

        self.state.tick(dt_sec);
        self.transport.push_inbound(ServerMessage::TickAck {
            tick: self.state.tick_count,
            entity_count: self.state.entities.len(),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dummy_server_processes_input_with_zero_latency() {
        let mut server = DummyServer::new(GameConfig::default(), 0.0);
        let initial_x = server.state.entities[0].x;

        server.send_client_input(
            1,
            PlayerInput {
                move_x: 1.0,
                move_y: 0.0,
                attack: false,
            },
        );
        server.tick(0.05);

        assert!(server.state.entities[0].x > initial_x);
        let acks = server.transport.poll_incoming();
        let cfg = server.state.config;
        let expected_count =
            1 + cfg.ally_bot_count + cfg.monster_count + usize::from(cfg.include_mid_boss);
        assert_eq!(
            acks,
            vec![ServerMessage::TickAck {
                tick: 1,
                entity_count: expected_count
            }]
        );
    }

    #[test]
    fn dummy_transport_respects_simulated_latency() {
        let mut server = DummyServer::new(GameConfig::default(), 100.0);
        let initial_x = server.state.entities[0].x;

        server.send_client_input(
            1,
            PlayerInput {
                move_x: 1.0,
                move_y: 0.0,
                attack: false,
            },
        );

        // 50ms elapsed: message should still be in flight
        server.tick(0.05);
        assert_eq!(server.state.entities[0].x, initial_x);

        // 100ms total elapsed: message delivered and processed
        server.tick(0.05);
        assert!(server.state.entities[0].x > initial_x);
    }
}
