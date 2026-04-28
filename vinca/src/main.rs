use bincode::{config::standard, Decode, Encode};
use fastembed::TextEmbedding;
use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};
use vinca::fastembed_relevance::{EMBEDDING_DIM, cosine_similarity, default_embedder, embed_text};
use vinca::typst_render::{TypstPngRenderer, TypstPreview, default_typst_renderer};

mod ui;

type Vector = [f32; EMBEDDING_DIM];
type VectorArena = Vec<Vector>;

#[derive(Clone, Copy, PartialEq, Eq, Encode, Decode)]
enum QuestionContent {
    Plain([u8; 90]),
    Typst([u8; 90]),
}

#[derive(Clone, Copy, PartialEq, Eq, Encode, Decode)]
enum AnswerContent {
    Plain([u8; 60]),
    Typst([u8; 60]),
}

#[derive(Clone, Copy, Encode, Decode)]
struct UtcTimestamp {
    secs: i64,
    nanos: u32,
}

impl UtcTimestamp {
    fn now() -> Self {
        let d = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
        Self { secs: d.as_secs() as i64, nanos: d.subsec_nanos() }
    }
}

#[derive(Clone, Copy, Encode, Decode, PartialEq, Eq)]
enum Rating { Bad, Good }

#[derive(Clone, Encode, Decode)]
struct Review {
    time_reviewed: UtcTimestamp,
    seconds_taken: u64,
    rating: Rating,
}

#[derive(Encode, Decode)]
struct Card {
    id: u64,
    question: QuestionContent,
    answer: AnswerContent,
    touched_time: u64,
    created_time: u64,
    // images
    // q_img_url: [u8; 200],
    // a_img_url: [u8; 200],
    // q_img_id: ImageHash,
    // a_img_id: ImageHash,
    // embeddings
    vector_id: usize,
    reviews: Vec<Review>,
}

/// Domain data saved to disk (no UI/ephemeral fields).
#[derive(Default, Encode, Decode)]
struct PersistedState {
    vectors: VectorArena,
    cards: Vec<Card>,
    card_associations: HashMap<u64, HashSet<u64>>,
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_decorations(false),
        ..Default::default()
    };
    eframe::run_native(
        "",
        options,
        Box::new(|cc| {
            egui_extras::install_image_loaders(&cc.egui_ctx);
            Ok(Box::new(FlashcardApp::default()))
        }),
    )
}

// struct FlashcardApp {
//     question: String,
//     answer: String,
//     show_answer: bool,
// }

struct Workspace {
    current_card_id: Option<u64>,
    question: QuestionContent,
    answer: AnswerContent,
    q_typst_preview: TypstPreview,
    a_typst_preview: TypstPreview,
    show_answer: bool,
    is_editing: bool,
    opened_at: u64,
}

enum UiAction {
    OpenCard(u64),
    ToggleAssociation(u64),
    NewCard,
    ToggleEdit,
    ToggleAnswer,
    CreateCard,
    SaveCard,
    DeleteCard,
    MarkReviewed(Rating),
    GoHome,
    StartReview,
    StartAddCards,
}

struct FlashcardApp {
    persisted: PersistedState,
    workspace: Workspace,
    embedder: TextEmbedding,
    typst_renderer: TypstPngRenderer,
    show_home: bool,
}

const PERSISTENCE_PATH: &str = "vinca.bin";

impl PersistedState {
    fn save(&self, path: impl AsRef<Path>) {
        let mut file = File::create(path.as_ref()).unwrap();
        bincode::encode_into_std_write(self, &mut file, standard()).unwrap();
    }

    fn load(path: impl AsRef<Path>) -> Self {
        let mut file = File::open(path.as_ref()).unwrap();
        bincode::decode_from_std_read(&mut file, standard()).unwrap()
    }
}

impl Workspace {
    fn new_card() -> Self {
        Self {
            current_card_id: None,
            question: QuestionContent::Plain([0; 90]),
            answer: AnswerContent::Plain([0; 60]),
            q_typst_preview: TypstPreview::Empty,
            a_typst_preview: TypstPreview::Empty,
            show_answer: false,
            is_editing: true,
            opened_at: 0,
        }
    }
}

impl Default for FlashcardApp {
    fn default() -> Self {
        let persisted = if std::path::Path::new(PERSISTENCE_PATH).exists() {
            PersistedState::load(PERSISTENCE_PATH)
        } else {
            PersistedState::default()
        };
        Self {
            persisted,
            workspace: Workspace::new_card(),
            embedder: default_embedder(),
            typst_renderer: default_typst_renderer(),
            show_home: true,
        }
    }
}

fn pad_string<const N: usize>(s: &str) -> [u8; N] {
    let mut buf = [0u8; N];
    let bytes = s.as_bytes();
    assert!(bytes.len() <= N, "String is too long");
    buf[..bytes.len()].copy_from_slice(bytes);
    buf
}

fn unpad_string(bytes: &[u8]) -> String {
    let len = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..len]).to_string()
}

fn truncate_to_bytes(s: &str, max_bytes: usize) -> &str {
    if s.len() <= max_bytes {
        return s;
    }

    let mut end = max_bytes;
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}

fn now_unix_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

impl FlashcardApp {
    fn combined_workspace_text(&self) -> String {
        format!(
            "{}\n{}",
            self.workspace.question.text(),
            self.workspace.answer.text()
        )
    }

    fn card_by_id(&self, card_id: u64) -> &Card {
        self.persisted
            .cards
            .iter()
            .find(|card| card.id == card_id)
            .unwrap()
    }

    fn card_by_id_mut(&mut self, card_id: u64) -> &mut Card {
        self.persisted
            .cards
            .iter_mut()
            .find(|card| card.id == card_id)
            .unwrap()
    }

    fn card_question(card: &Card) -> String {
        card.question.text()
    }

    fn card_label(card: &Card) -> String {
        Self::card_question(card)
    }

    fn refresh_workspace_previews(&mut self) {
        self.workspace.q_typst_preview = match &self.workspace.question {
            QuestionContent::Typst(bytes) => self.typst_renderer.render_preview(&unpad_string(bytes)),
            QuestionContent::Plain(_) => TypstPreview::Empty,
        };
        self.workspace.a_typst_preview = match &self.workspace.answer {
            AnswerContent::Typst(bytes) => self.typst_renderer.render_preview(&unpad_string(bytes)),
            AnswerContent::Plain(_) => TypstPreview::Empty,
        };
    }

    fn open_card(&mut self, card_id: u64) {
        let card = self.card_by_id(card_id);
        self.workspace = Workspace {
            current_card_id: Some(card.id),
            question: card.question,
            answer: card.answer,
            q_typst_preview: TypstPreview::Empty,
            a_typst_preview: TypstPreview::Empty,
            show_answer: false,
            is_editing: false,
            opened_at: now_unix_seconds(),
        };
        self.refresh_workspace_previews();
    }

    fn save_current_card(&mut self) {
        let question = self.workspace.question;
        let answer = self.workspace.answer;
        let combined = format!("{}\n{}", question.text(), answer.text());
        let vector = embed_text(&mut self.embedder, &combined);
        self.refresh_workspace_previews();
        ensure_typst_preview(&question, &self.workspace.q_typst_preview);
        ensure_typst_preview(&answer, &self.workspace.a_typst_preview);
        let touched_time = now_unix_seconds();

        if let Some(card_id) = self.workspace.current_card_id {
            let vector_id = self.card_by_id(card_id).vector_id;
            self.persisted.vectors[vector_id] = vector;
            let card = self.card_by_id_mut(card_id);
            card.question = question;
            card.answer = answer;
            card.touched_time = touched_time;
        } else {
            let vector_id = self.persisted.vectors.len();
            self.persisted.vectors.push(vector);
            let card_id = rand::random::<u64>();
            self.persisted.cards.push(Card {
                id: card_id,
                question,
                answer,
                touched_time,
                created_time: touched_time,
                vector_id,
                reviews: vec![],
            });
            self.workspace.current_card_id = Some(card_id);
        }

        self.workspace.is_editing = false;
        self.workspace.show_answer = false;
    }

    fn delete_current_card(&mut self) {
        let Some(card_id) = self.workspace.current_card_id else { return };

        // Remove all bidirectional associations
        let neighbors: Vec<u64> = self.persisted.card_associations
            .get(&card_id).cloned().unwrap_or_default().into_iter().collect();
        for neighbor in neighbors {
            remove_association(&mut self.persisted.card_associations, card_id, neighbor);
        }
        // The card's own entry may still remain if it had no neighbors; clean it up
        self.persisted.card_associations.remove(&card_id);

        self.persisted.cards.retain(|c| c.id != card_id);
        // Leave the vector slot in place to avoid re-indexing all other cards' vector_ids

        self.workspace = Workspace::new_card();
        self.show_home = true;
    }

    fn mark_reviewed(&mut self, rating: Rating) {
        if let Some(card_id) = self.workspace.current_card_id {
            let seconds_taken = now_unix_seconds().saturating_sub(self.workspace.opened_at);
            let card = self.card_by_id_mut(card_id);
            card.reviews.push(Review { time_reviewed: UtcTimestamp::now(), seconds_taken, rating });
            card.touched_time = now_unix_seconds();
        }
    }

    fn due_count(&self) -> usize {
        let now = now_unix_seconds();
        self.persisted.cards.iter().filter(|c| card_is_due(c, now)).count()
    }

    fn most_due_card_id(&self) -> Option<u64> {
        let now = now_unix_seconds();
        self.persisted.cards.iter()
            .filter(|c| card_is_due(c, now))
            .min_by_key(|c| c.reviews.last().map(|r| r.time_reviewed.secs).unwrap_or(0))
            .map(|c| c.id)
    }

    fn current_reference_vector(&mut self) -> Option<Vector> {
        let combined = self.combined_workspace_text();
        if combined.trim().is_empty() {
            return None;
        }

        if let Some(card_id) = self.workspace.current_card_id {
            let card = self.card_by_id(card_id);
            if card.question == self.workspace.question && card.answer == self.workspace.answer {
                return Some(self.persisted.vectors[card.vector_id]);
            }
        }

        Some(embed_text(&mut self.embedder, &combined))
    }

    fn similar_cards(&mut self) -> Vec<(u64, f32)> {
        let current_vector = match self.current_reference_vector() {
            Some(vector) => vector,
            None => return Vec::new(),
        };
        let current_card_id = self.workspace.current_card_id;
        let linked: std::collections::HashSet<u64> = current_card_id
            .and_then(|id| self.persisted.card_associations.get(&id))
            .cloned()
            .unwrap_or_default();

        let mut all: Vec<(u64, f32)> = self.persisted.cards.iter()
            .filter(|card| Some(card.id) != current_card_id)
            .map(|card| (card.id, cosine_similarity(&current_vector, &self.persisted.vectors[card.vector_id])))
            .collect();
        all.sort_by(|a, b| b.1.total_cmp(&a.1));

        // Linked cards always shown first, then top similar (non-linked)
        let mut result: Vec<(u64, f32)> = all.iter().filter(|(id, _)| linked.contains(id)).cloned().collect();
        result.extend(all.into_iter().filter(|(id, _)| !linked.contains(id)).take(8));
        result
    }

    fn are_associated(&self, other_card_id: u64) -> bool {
        let Some(current_card_id) = self.workspace.current_card_id else {
            return false;
        };
        if current_card_id == other_card_id {
            return false;
        }
        self.persisted
            .card_associations
            .get(&current_card_id)
            .is_some_and(|neighbors| neighbors.contains(&other_card_id))
    }

    fn toggle_association(&mut self, other_card_id: u64) {
        let Some(current_card_id) = self.workspace.current_card_id else {
            return;
        };
        if current_card_id == other_card_id {
            return;
        }

        if self.are_associated(other_card_id) {
            remove_association(
                &mut self.persisted.card_associations,
                current_card_id,
                other_card_id,
            );
        } else {
            add_association(
                &mut self.persisted.card_associations,
                current_card_id,
                other_card_id,
            );
        }
    }

    fn recent_card_ids(&self) -> Vec<u64> {
        let mut cards = self.persisted.cards.iter().collect::<Vec<_>>();
        cards.sort_by(|a, b| {
            b.touched_time
                .cmp(&a.touched_time)
                .then_with(|| b.id.cmp(&a.id))
        });
        cards
            .into_iter()
            .filter(|card| card.touched_time > 0)
            .take(20)
            .map(|card| card.id)
            .collect()
    }
}

fn ensure_typst_preview<T>(content: &T, preview: &TypstPreview)
where
    T: ContentKind,
{
    if content.is_typst() {
        let TypstPreview::Rendered(_) = preview else {
            panic!("typst source must compile before save");
        };
    }
}

trait ContentKind {
    fn text(&self) -> String;
    fn set_text(&mut self, text: &str);
    fn toggle_kind(&mut self);
    fn is_typst(&self) -> bool;
    fn capacity(&self) -> usize;
}

impl ContentKind for QuestionContent {
    fn text(&self) -> String {
        match self {
            Self::Plain(bytes) => unpad_string(bytes),
            Self::Typst(bytes) => unpad_string(bytes),
        }
    }

    fn set_text(&mut self, text: &str) {
        let text = truncate_to_bytes(text, self.capacity());
        *self = match self {
            Self::Plain(_) => Self::Plain(pad_string::<90>(text)),
            Self::Typst(_) => Self::Typst(pad_string::<90>(text)),
        };
    }

    fn toggle_kind(&mut self) {
        let text = self.text();
        *self = match self {
            Self::Plain(_) => Self::Typst(pad_string::<90>(&text)),
            Self::Typst(_) => Self::Plain(pad_string::<90>(&text)),
        };
    }

    fn is_typst(&self) -> bool {
        matches!(self, Self::Typst(_))
    }

    fn capacity(&self) -> usize {
        90
    }
}

impl ContentKind for AnswerContent {
    fn text(&self) -> String {
        match self {
            Self::Plain(bytes) => unpad_string(bytes),
            Self::Typst(bytes) => unpad_string(bytes),
        }
    }

    fn set_text(&mut self, text: &str) {
        let text = truncate_to_bytes(text, self.capacity());
        *self = match self {
            Self::Plain(_) => Self::Plain(pad_string::<60>(text)),
            Self::Typst(_) => Self::Typst(pad_string::<60>(text)),
        };
    }

    fn toggle_kind(&mut self) {
        let text = self.text();
        *self = match self {
            Self::Plain(_) => Self::Typst(pad_string::<60>(&text)),
            Self::Typst(_) => Self::Plain(pad_string::<60>(&text)),
        };
    }

    fn is_typst(&self) -> bool {
        matches!(self, Self::Typst(_))
    }

    fn capacity(&self) -> usize {
        60
    }
}

fn card_is_due(card: &Card, now: u64) -> bool {
    match card.reviews.last() {
        None => true,
        Some(r) => {
            let last = r.time_reviewed.secs as u64;
            if card.created_time == 0 { return true; }
            last.saturating_sub(card.created_time) < now.saturating_sub(last)
        }
    }
}

fn add_association(
    associations: &mut HashMap<u64, HashSet<u64>>,
    lhs: u64,
    rhs: u64,
) {
    associations.entry(lhs).or_default().insert(rhs);
    associations.entry(rhs).or_default().insert(lhs);
}

fn remove_association(
    associations: &mut HashMap<u64, HashSet<u64>>,
    lhs: u64,
    rhs: u64,
) {
    if let Some(neighbors) = associations.get_mut(&lhs) {
        neighbors.remove(&rhs);
        if neighbors.is_empty() {
            associations.remove(&lhs);
        }
    }
    if let Some(neighbors) = associations.get_mut(&rhs) {
        neighbors.remove(&lhs);
        if neighbors.is_empty() {
            associations.remove(&rhs);
        }
    }
}
