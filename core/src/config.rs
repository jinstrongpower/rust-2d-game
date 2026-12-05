//! Runtime-tunable game configuration matching `web/data/config.json`.
//!
//! Includes a zero-dependency JSON parser so WASM builds stay crate-free
//! and support live hot-reloading via `update_config_json()`.

#[derive(Debug, Clone, Copy)]
pub struct GameConfig {
    // world
    pub world_width: f32,
    pub world_height: f32,
    // player
    pub player_speed: f32,
    pub sprint_multiplier: f32,
    pub carry_slow_per_item: f32,
    pub max_carry: usize,
    pub revive_sec: f32,
    pub god_mode: bool,
    pub max_shield: f32,
    // lighting
    pub darkness_alpha: f32,
    pub flashlight_radius: f32,
    pub flashlight_angle_deg: f32,
    pub ambient_radius: f32,
    pub flicker_intensity: f32,
    pub heartbeat_distance: f32,
    // noise
    pub walk_radius: f32,
    pub sprint_radius: f32,
    pub attack_radius: f32,
    pub throw_radius: f32,
    pub noise_decay_per_sec: f32,
    // ai
    pub hearing_sensitivity: f32,
    pub monster_speed: f32,
    pub boss_speed: f32,
    pub freeze_on_light: bool,
    pub flee_on_light: bool,
    pub ally_bot_count: usize,
    pub monster_count: usize,
    pub include_mid_boss: bool,
    // extraction
    pub round_duration_sec: f32,
    pub quota_target: f32,
    pub loot_count: usize,
    pub loot_base_value: f32,
    pub zone_x: f32,
    pub zone_y: f32,
    pub zone_radius: f32,
    // network
    pub simulated_latency_ms: f32,
    // animation defaults
    pub idle_frames: u32,
    pub walk_frames: u32,
    pub attack_frames: u32,
    pub idle_frame_duration: f32,
    pub walk_frame_duration: f32,
}

impl Default for GameConfig {
    fn default() -> Self {
        Self {
            world_width: 1280.0,
            world_height: 720.0,
            player_speed: 145.0,
            sprint_multiplier: 1.55,
            carry_slow_per_item: 0.12,
            max_carry: 3,
            revive_sec: 3.0,
            god_mode: false,
            max_shield: 0.0,
            darkness_alpha: 0.92,
            flashlight_radius: 175.0,
            flashlight_angle_deg: 52.0,
            ambient_radius: 44.0,
            flicker_intensity: 0.15,
            heartbeat_distance: 150.0,
            walk_radius: 55.0,
            sprint_radius: 145.0,
            attack_radius: 130.0,
            throw_radius: 190.0,
            noise_decay_per_sec: 110.0,
            hearing_sensitivity: 1.0,
            monster_speed: 78.0,
            boss_speed: 62.0,
            freeze_on_light: true,
            flee_on_light: false,
            ally_bot_count: 2,
            monster_count: 13,
            include_mid_boss: true,
            round_duration_sec: 180.0,
            quota_target: 500.0,
            loot_count: 18,
            loot_base_value: 75.0,
            zone_x: 110.0,
            zone_y: 360.0,
            zone_radius: 48.0,
            simulated_latency_ms: 0.0,
            idle_frames: 4,
            walk_frames: 8,
            attack_frames: 8,
            idle_frame_duration: 0.25,
            walk_frame_duration: 0.085,
        }
    }
}

impl GameConfig {
    /// Applies a full or partial JSON config object onto `self`.
    /// Returns `false` if the input is not valid JSON or not a JSON object.
    pub fn apply_json(&mut self, json: &str) -> bool {
        let mut parser = JsonParser::new(json);
        let Some(root) = parser.parse_value() else {
            return false;
        };
        parser.skip_ws();
        if !parser.is_eof() {
            return false;
        }
        let JsonVal::Object(sections) = root else {
            return false;
        };

        for (sec_name, sec_val) in &sections {
            let JsonVal::Object(fields) = sec_val else {
                continue;
            };
            match sec_name.as_str() {
                "world" => self.apply_world(fields),
                "player" => self.apply_player(fields),
                "lighting" => self.apply_lighting(fields),
                "noise" => self.apply_noise(fields),
                "ai" => self.apply_ai(fields),
                "extraction" => self.apply_extraction(fields),
                "network" => self.apply_network(fields),
                _ => {}
            }
        }
        true
    }

    fn apply_world(&mut self, fields: &[(String, JsonVal)]) {
        for (k, v) in fields {
            match (k.as_str(), v.as_f32()) {
                ("width", Some(n)) => self.world_width = n.clamp(160.0, 4096.0),
                ("height", Some(n)) => self.world_height = n.clamp(120.0, 4096.0),
                _ => {}
            }
        }
    }

    fn apply_player(&mut self, fields: &[(String, JsonVal)]) {
        for (k, v) in fields {
            match k.as_str() {
                "speed" => if let Some(n) = v.as_f32() { self.player_speed = n.clamp(20.0, 600.0); },
                "sprintMultiplier" => if let Some(n) = v.as_f32() { self.sprint_multiplier = n.clamp(1.0, 3.0); },
                "carrySlowPerItem" => if let Some(n) = v.as_f32() { self.carry_slow_per_item = n.clamp(0.0, 0.45); },
                "maxCarry" => if let Some(n) = v.as_usize() { self.max_carry = n.clamp(1, 20); },
                "reviveSec" => if let Some(n) = v.as_f32() { self.revive_sec = n.clamp(0.1, 15.0); },
                "godMode" => if let Some(b) = v.as_bool() { self.god_mode = b; },
                "maxShield" => if let Some(n) = v.as_f32() { self.max_shield = n.clamp(0.0, 500.0); },
                _ => {}
            }
        }
    }

    fn apply_lighting(&mut self, fields: &[(String, JsonVal)]) {
        for (k, v) in fields {
            match (k.as_str(), v.as_f32()) {
                ("darknessAlpha", Some(n)) => self.darkness_alpha = n.clamp(0.0, 1.0),
                ("flashlightRadius", Some(n)) => self.flashlight_radius = n.clamp(20.0, 800.0),
                ("flashlightAngleDeg", Some(n)) => self.flashlight_angle_deg = n.clamp(10.0, 180.0),
                ("ambientRadius", Some(n)) => self.ambient_radius = n.clamp(8.0, 300.0),
                ("flickerIntensity", Some(n)) => self.flicker_intensity = n.clamp(0.0, 1.0),
                ("heartbeatDistance", Some(n)) => self.heartbeat_distance = n.clamp(20.0, 500.0),
                _ => {}
            }
        }
    }

    fn apply_noise(&mut self, fields: &[(String, JsonVal)]) {
        for (k, v) in fields {
            match (k.as_str(), v.as_f32()) {
                ("walkRadius", Some(n)) => self.walk_radius = n.clamp(0.0, 400.0),
                ("sprintRadius", Some(n)) => self.sprint_radius = n.clamp(0.0, 600.0),
                ("attackRadius", Some(n)) => self.attack_radius = n.clamp(0.0, 600.0),
                ("throwRadius", Some(n)) => self.throw_radius = n.clamp(0.0, 800.0),
                ("decayPerSec", Some(n)) => self.noise_decay_per_sec = n.clamp(10.0, 600.0),
                _ => {}
            }
        }
    }

    fn apply_ai(&mut self, fields: &[(String, JsonVal)]) {
        for (k, v) in fields {
            match k.as_str() {
                "hearingSensitivity" => if let Some(n) = v.as_f32() { self.hearing_sensitivity = n.clamp(0.0, 4.0); },
                "monsterSpeed" => if let Some(n) = v.as_f32() { self.monster_speed = n.clamp(5.0, 350.0); },
                "bossSpeed" => if let Some(n) = v.as_f32() { self.boss_speed = n.clamp(5.0, 300.0); },
                "freezeOnLight" => if let Some(b) = v.as_bool() { self.freeze_on_light = b; },
                "fleeOnLight" => if let Some(b) = v.as_bool() { self.flee_on_light = b; },
                "allyBotCount" => if let Some(n) = v.as_usize() { self.ally_bot_count = n.clamp(0, 8); },
                "monsterCount" => if let Some(n) = v.as_usize() { self.monster_count = n.clamp(0, 40); },
                "includeMidBoss" => if let Some(b) = v.as_bool() { self.include_mid_boss = b; },
                _ => {}
            }
        }
    }

    fn apply_extraction(&mut self, fields: &[(String, JsonVal)]) {
        for (k, v) in fields {
            match k.as_str() {
                "roundDurationSec" => if let Some(n) = v.as_f32() { self.round_duration_sec = n.clamp(5.0, 3600.0); },
                "quotaTarget" => if let Some(n) = v.as_f32() { self.quota_target = n.clamp(10.0, 100000.0); },
                "lootCount" => if let Some(n) = v.as_usize() { self.loot_count = n.clamp(1, 60); },
                "lootBaseValue" => if let Some(n) = v.as_f32() { self.loot_base_value = n.clamp(1.0, 10000.0); },
                "zoneX" => if let Some(n) = v.as_f32() { self.zone_x = n.clamp(16.0, self.world_width - 16.0); },
                "zoneY" => if let Some(n) = v.as_f32() { self.zone_y = n.clamp(16.0, self.world_height - 16.0); },
                "zoneRadius" => if let Some(n) = v.as_f32() { self.zone_radius = n.clamp(16.0, 240.0); },
                _ => {}
            }
        }
    }

    fn apply_network(&mut self, fields: &[(String, JsonVal)]) {
        for (k, v) in fields {
            if k == "simulatedLatencyMs" {
                if let Some(n) = v.as_f32() {
                    self.simulated_latency_ms = n.clamp(0.0, 1000.0);
                }
            }
        }
    }
}

// --- Minimal zero-dependency JSON parser ---

#[allow(dead_code)]
enum JsonVal {
    Null,
    Bool(bool),
    Number(f64),
    Str(String),
    Array(Vec<JsonVal>),
    Object(Vec<(String, JsonVal)>),
}

impl JsonVal {
    fn as_f32(&self) -> Option<f32> {
        match *self {
            JsonVal::Number(n) if n.is_finite() => Some(n as f32),
            _ => None,
        }
    }

    fn as_usize(&self) -> Option<usize> {
        match *self {
            JsonVal::Number(n) if n.is_finite() && n >= 0.0 => Some(n.round() as usize),
            _ => None,
        }
    }

    fn as_bool(&self) -> Option<bool> {
        match *self {
            JsonVal::Bool(b) => Some(b),
            _ => None,
        }
    }
}

struct JsonParser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsonParser<'a> {
    fn new(input: &'a str) -> Self {
        Self { bytes: input.as_bytes(), pos: 0 }
    }

    fn is_eof(&self) -> bool {
        self.pos >= self.bytes.len()
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn skip_ws(&mut self) {
        while let Some(b) = self.peek() {
            if matches!(b, b' ' | b'\t' | b'\n' | b'\r') {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn parse_value(&mut self) -> Option<JsonVal> {
        self.skip_ws();
        match self.peek()? {
            b'{' => self.parse_object(),
            b'[' => self.parse_array(),
            b'"' => self.parse_string().map(JsonVal::Str),
            b't' => self.eat_literal(b"true").then_some(JsonVal::Bool(true)),
            b'f' => self.eat_literal(b"false").then_some(JsonVal::Bool(false)),
            b'n' => self.eat_literal(b"null").then_some(JsonVal::Null),
            b'-' | b'0'..=b'9' => self.parse_number().map(JsonVal::Number),
            _ => None,
        }
    }

    fn eat_literal(&mut self, lit: &[u8]) -> bool {
        if self.bytes[self.pos..].starts_with(lit) {
            self.pos += lit.len();
            true
        } else {
            false
        }
    }

    fn parse_object(&mut self) -> Option<JsonVal> {
        self.pos += 1; // '{'
        self.skip_ws();
        let mut entries = Vec::new();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Some(JsonVal::Object(entries));
        }
        loop {
            self.skip_ws();
            let key = self.parse_string()?;
            self.skip_ws();
            if self.peek() != Some(b':') {
                return None;
            }
            self.pos += 1;
            let val = self.parse_value()?;
            entries.push((key, val));
            self.skip_ws();
            match self.peek()? {
                b',' => self.pos += 1,
                b'}' => {
                    self.pos += 1;
                    return Some(JsonVal::Object(entries));
                }
                _ => return None,
            }
        }
    }

    fn parse_array(&mut self) -> Option<JsonVal> {
        self.pos += 1; // '['
        self.skip_ws();
        let mut items = Vec::new();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Some(JsonVal::Array(items));
        }
        loop {
            items.push(self.parse_value()?);
            self.skip_ws();
            match self.peek()? {
                b',' => self.pos += 1,
                b']' => {
                    self.pos += 1;
                    return Some(JsonVal::Array(items));
                }
                _ => return None,
            }
        }
    }

    fn parse_string(&mut self) -> Option<String> {
        if self.peek() != Some(b'"') {
            return None;
        }
        self.pos += 1;
        let mut out = String::new();
        while let Some(b) = self.peek() {
            self.pos += 1;
            match b {
                b'"' => return Some(out),
                b'\\' => {
                    let esc = self.peek()?;
                    self.pos += 1;
                    match esc {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        _ => out.push(esc as char),
                    }
                }
                _ => out.push(b as char),
            }
        }
        None
    }

    fn parse_number(&mut self) -> Option<f64> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        while let Some(b) = self.peek() {
            if matches!(b, b'0'..=b'9' | b'.' | b'e' | b'E' | b'+' | b'-') {
                self.pos += 1;
            } else {
                break;
            }
        }
        let s = std::str::from_utf8(&self.bytes[start..self.pos]).ok()?;
        s.parse::<f64>().ok()
    }
}
