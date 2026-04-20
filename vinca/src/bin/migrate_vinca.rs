/// Migration: V8 (no created_time, no rating) -> V9 (created_time on Card, rating on Review).
/// Run: cargo run --bin migrate_vinca -- <input.bin> <output.bin>
use bincode::{config::standard, Decode, Encode};
use std::collections::{HashMap, HashSet};
use std::fs::File;

type Vector = [f32; 384];

#[derive(Clone, Copy, PartialEq, Eq, Encode, Decode)]
enum QuestionContent { Plain([u8; 90]), Typst([u8; 90]) }

#[derive(Clone, Copy, PartialEq, Eq, Encode, Decode)]
enum AnswerContent { Plain([u8; 60]), Typst([u8; 60]) }

#[derive(Clone, Copy, Encode, Decode)]
struct UtcTimestamp { secs: i64, nanos: u32 }

// ── V8 (old) ──────────────────────────────────────────────────────────────────

#[derive(Encode, Decode)]
struct V8Review { time_reviewed: UtcTimestamp, seconds_taken: u64 }

#[derive(Encode, Decode)]
struct V8Card { id: u64, question: QuestionContent, answer: AnswerContent, touched_time: u64, vector_id: usize, reviews: Vec<V8Review> }

#[derive(Default, Encode, Decode)]
struct V8State { vectors: Vec<Vector>, cards: Vec<V8Card>, card_associations: HashMap<u64, HashSet<u64>> }

// ── V9 (new) ──────────────────────────────────────────────────────────────────

#[derive(Clone, Copy, Encode, Decode, PartialEq, Eq)]
enum Rating { Bad, Good }

#[derive(Encode, Decode)]
struct V9Review { time_reviewed: UtcTimestamp, seconds_taken: u64, rating: Rating }

#[derive(Encode, Decode)]
struct V9Card { id: u64, question: QuestionContent, answer: AnswerContent, touched_time: u64, created_time: u64, vector_id: usize, reviews: Vec<V9Review> }

#[derive(Default, Encode, Decode)]
struct V9State { vectors: Vec<Vector>, cards: Vec<V9Card>, card_associations: HashMap<u64, HashSet<u64>> }

// ── Migration ─────────────────────────────────────────────────────────────────

fn migrate(old: V8State) -> V9State {
    V9State {
        vectors: old.vectors,
        card_associations: old.card_associations,
        cards: old.cards.into_iter().map(|c| V9Card {
            id: c.id, question: c.question, answer: c.answer,
            touched_time: c.touched_time,
            // touched_time is the best proxy we have; 0 marks unknown (→ always due)
            created_time: c.touched_time,
            vector_id: c.vector_id,
            reviews: c.reviews.into_iter().map(|r| V9Review {
                time_reviewed: r.time_reviewed,
                seconds_taken: r.seconds_taken,
                rating: Rating::Good,  // assume historical reviews were good
            }).collect(),
        }).collect(),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    assert!(args.len() == 3, "usage: migrate_vinca <input.bin> <output.bin>");
    let old: V8State = bincode::decode_from_std_read(&mut File::open(&args[1]).unwrap(), standard()).unwrap();
    let new = migrate(old);
    bincode::encode_into_std_write(&new, &mut File::create(&args[2]).unwrap(), standard()).unwrap();
    println!("done: {} -> {}", args[1], args[2]);
}
