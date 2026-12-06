use crate::{Position::Position, profile::WIDTH};

#[derive(Clone, Debug)]
pub struct Accessor {
    pub uid : u64,
    pub(crate) access_cards : Vec<u16>,
}

impl Accessor {

    pub fn new(og_access_cards : [u16; 4]) -> Self {
        Self {
            uid : (og_access_cards[0] as u64)
                | ((og_access_cards[1] as u64) << 8)
                | ((og_access_cards[2] as u64) << 16)
                | ((og_access_cards[3] as u64) << 24),
            access_cards : og_access_cards.to_vec()
        }
    }

    pub fn add_access_cards(&mut self, access_card : u16) {
        if !self.access_cards.contains(&access_card) {
            self.access_cards.push(access_card);
        }
    }

    pub fn has_access(&self, access_level : &u16) -> bool {
        self.access_cards.contains(access_level)
    }

    pub fn og_access_cards(&self) -> &[u16] {
        let len = self.access_cards.len().min(4);
        &self.access_cards[..len]
    }

    pub fn is_subsumed_by(&self, accessor : &Accessor) -> bool {

        let og_cards = self.og_access_cards();

        for card in og_cards {

            if !accessor.has_access(card) {
                return false;
            }

        }

        true
    }

}

pub fn get_pos_from_access_card(access_card : &u16) -> Position {
    Position {
        x: access_card % WIDTH,
        y: access_card / WIDTH,
    }
}

pub fn get_access_card_from_pos(pos: &Position) -> u16 {
    pos.y * WIDTH + pos.x
}