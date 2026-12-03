//! Room-based dungeon layout, wall collision, and zero-copy room/wall buffers.
//! Headless only: no rendering or pixel code.

pub const ROOM_RECORD_STRIDE: usize = 6;
pub const WALL_RECORD_STRIDE: usize = 4;
pub const WALL_THICKNESS: f32 = 12.0;
const DOOR_WIDTH: f32 = 72.0;

#[derive(Debug, Clone, Copy)]
pub struct Room {
    pub id: u32,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub is_safe: bool,
    pub monster_quota: usize,
}

impl Room {
    pub fn area(&self) -> f32 {
        self.w * self.h
    }

    pub fn center(&self) -> (f32, f32) {
        (self.x + self.w * 0.5, self.y + self.h * 0.5)
    }

    pub fn contains_padded(&self, px: f32, py: f32, pad: f32) -> bool {
        px >= self.x + pad
            && px <= self.x + self.w - pad
            && py >= self.y + pad
            && py <= self.y + self.h - pad
    }
}

#[derive(Debug, Clone, Copy)]
pub struct WallRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

#[derive(Debug, Clone)]
pub struct MapLayout {
    pub width: f32,
    pub height: f32,
    pub rooms: Vec<Room>,
    pub walls: Vec<WallRect>,
}

/// Computes monster spawn count from room area so larger rooms spawn more monsters.
pub fn monster_count_for_area(area: f32) -> usize {
    if area < 60_000.0 {
        1
    } else if area < 95_000.0 {
        2
    } else if area < 108_000.0 {
        3
    } else {
        4
    }
}

impl MapLayout {
    /// Builds a room-based facility layout scaled to `(world_w, world_h)`.
    /// Default `1280 x 720` (4x the original `640 x 360` map) has 1 safe extraction room
    /// plus 6 monster rooms of Small, Medium, and Large sizes connected by a central corridor.
    pub fn generate(world_w: f32, world_h: f32) -> Self {
        let sx = (world_w / 1280.0).max(0.5);
        let sy = (world_h / 720.0).max(0.5);
        let t = WALL_THICKNESS;
        let door = (DOOR_WIDTH * sx.min(sy)).max(48.0);

        // Room specs: (x, y, w, h, is_safe, door_side)
        // door_side: 0=right, 1=bottom, 2=top
        let specs: [(f32, f32, f32, f32, bool, u8); 7] = [
            // Safe extraction lobby (left)
            (24.0, 210.0, 196.0, 300.0, true, 0),
            // Top row: Small, Medium, Large
            (260.0, 28.0, 220.0, 252.0, false, 1),  // Small (~55k) -> 1
            (520.0, 28.0, 320.0, 252.0, false, 1),  // Medium (~80k) -> 2
            (880.0, 28.0, 372.0, 282.0, false, 1),  // Large (~105k) -> 3
            // Bottom row: Small, Medium, XL
            (260.0, 440.0, 200.0, 252.0, false, 2), // Small (~50k) -> 1
            (500.0, 440.0, 320.0, 252.0, false, 2), // Medium (~80k) -> 2
            (860.0, 410.0, 392.0, 282.0, false, 2), // XL (~110k) -> 4
        ];

        let mut rooms = Vec::with_capacity(specs.len());
        let mut walls = Vec::with_capacity(specs.len() * 5);

        for (idx, &(rx, ry, rw, rh, is_safe, door_side)) in specs.iter().enumerate() {
            let x = rx * sx;
            let y = ry * sy;
            let w = rw * sx;
            let h = rh * sy;
            let design_area = rw * rh;
            let monster_quota = if is_safe {
                0
            } else {
                monster_count_for_area(design_area)
            };

            rooms.push(Room {
                id: idx as u32,
                x,
                y,
                w,
                h,
                is_safe,
                monster_quota,
            });

            if door_side == 2 {
                push_h_wall_with_door(&mut walls, x, y, w, t, door);
            } else {
                walls.push(WallRect { x, y, w, h: t });
            }
            if door_side == 1 {
                push_h_wall_with_door(&mut walls, x, y + h - t, w, t, door);
            } else {
                walls.push(WallRect { x, y: y + h - t, w, h: t });
            }
            walls.push(WallRect { x, y, w: t, h });
            if door_side == 0 {
                push_v_wall_with_door(&mut walls, x + w - t, y, t, h, door);
            } else {
                walls.push(WallRect { x: x + w - t, y, w: t, h });
            }
        }

        Self {
            width: world_w,
            height: world_h,
            rooms,
            walls,
        }
    }

    pub fn monster_rooms(&self) -> impl Iterator<Item = (usize, &Room)> {
        self.rooms.iter().enumerate().filter(|(_, r)| !r.is_safe)
    }

    pub fn largest_monster_room(&self) -> Option<(usize, &Room)> {
        self.monster_rooms().max_by(|a, b| {
            a.1.area()
                .partial_cmp(&b.1.area())
                .unwrap_or(std::cmp::Ordering::Equal)
        })
    }

    pub fn total_room_monster_quota(&self) -> usize {
        self.rooms.iter().map(|r| r.monster_quota).sum()
    }

    /// Resolves circle vs wall AABB collisions, pushing `(x, y)` out smoothly.
    pub fn resolve_circle_collision(&self, x: &mut f32, y: &mut f32, radius: f32) -> bool {
        let mut hit = false;
        for wall in &self.walls {
            let closest_x = x.clamp(wall.x, wall.x + wall.w);
            let closest_y = y.clamp(wall.y, wall.y + wall.h);
            let dx = *x - closest_x;
            let dy = *y - closest_y;
            let dist_sq = dx * dx + dy * dy;
            if dist_sq < radius * radius {
                hit = true;
                if dist_sq > 1e-6 {
                    let dist = dist_sq.sqrt();
                    let overlap = radius - dist;
                    *x += (dx / dist) * overlap;
                    *y += (dy / dist) * overlap;
                } else {
                    let left_pen = (*x - wall.x).abs();
                    let right_pen = (wall.x + wall.w - *x).abs();
                    let top_pen = (*y - wall.y).abs();
                    let bot_pen = (wall.y + wall.h - *y).abs();
                    let min_pen = left_pen.min(right_pen).min(top_pen).min(bot_pen);
                    if min_pen == left_pen {
                        *x = wall.x - radius;
                    } else if min_pen == right_pen {
                        *x = wall.x + wall.w + radius;
                    } else if min_pen == top_pen {
                        *y = wall.y - radius;
                    } else {
                        *y = wall.y + wall.h + radius;
                    }
                }
            }
        }
        hit
    }

    /// Writes zero-copy room buffer (stride 6): `[id, x, y, w, h, monster_quota]`
    pub fn write_room_buffer(&self, out: &mut Vec<f32>) {
        out.clear();
        out.reserve(self.rooms.len() * ROOM_RECORD_STRIDE);
        for r in &self.rooms {
            out.push(r.id as f32);
            out.push(r.x);
            out.push(r.y);
            out.push(r.w);
            out.push(r.h);
            out.push(r.monster_quota as f32);
        }
    }

    /// Writes zero-copy wall buffer (stride 4): `[x, y, w, h]`
    pub fn write_wall_buffer(&self, out: &mut Vec<f32>) {
        out.clear();
        out.reserve(self.walls.len() * WALL_RECORD_STRIDE);
        for w in &self.walls {
            out.push(w.x);
            out.push(w.y);
            out.push(w.w);
            out.push(w.h);
        }
    }
}

fn push_h_wall_with_door(walls: &mut Vec<WallRect>, x: f32, y: f32, w: f32, t: f32, door: f32) {
    let seg = ((w - door) * 0.5).max(t);
    walls.push(WallRect { x, y, w: seg, h: t });
    let right_x = x + w - seg;
    if right_x > x + seg {
        walls.push(WallRect {
            x: right_x,
            y,
            w: seg,
            h: t,
        });
    }
}

fn push_v_wall_with_door(walls: &mut Vec<WallRect>, x: f32, y: f32, t: f32, h: f32, door: f32) {
    let seg = ((h - door) * 0.5).max(t);
    walls.push(WallRect { x, y, w: t, h: seg });
    let bot_y = y + h - seg;
    if bot_y > y + seg {
        walls.push(WallRect {
            x,
            y: bot_y,
            w: t,
            h: seg,
        });
    }
}
