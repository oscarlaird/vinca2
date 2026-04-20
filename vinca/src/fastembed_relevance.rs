use fastembed::{EmbeddingModel, RerankInitOptions, RerankerModel, TextEmbedding, TextInitOptions, TextRerank};

pub const EMBEDDING_DIM: usize = 384;

/// Small default embedding model with solid semantic-search behavior.
pub fn default_embedder() -> TextEmbedding {
    TextEmbedding::try_new(
        TextInitOptions::new(EmbeddingModel::AllMiniLML6V2).with_show_download_progress(false),
    )
    .unwrap()
}

/// Small built-in English reranker.
pub fn default_reranker() -> TextRerank {
    TextRerank::try_new(
        RerankInitOptions::new(RerankerModel::JINARerankerV1TurboEn)
            .with_show_download_progress(false),
    )
    .unwrap()
}

pub fn cosine_similarity(lhs: &[f32], rhs: &[f32]) -> f32 {
    assert_eq!(lhs.len(), rhs.len(), "embedding length mismatch");

    let lhs_norm = lhs.iter().map(|v| v * v).sum::<f32>().sqrt();
    let rhs_norm = rhs.iter().map(|v| v * v).sum::<f32>().sqrt();
    assert!(lhs_norm != 0.0, "cannot compare zero-length embedding norm");
    assert!(rhs_norm != 0.0, "cannot compare zero-length embedding norm");

    let dot = lhs.iter().zip(rhs).map(|(a, b)| a * b).sum::<f32>();
    dot / (lhs_norm * rhs_norm)
}

pub fn embed_text(embedder: &mut TextEmbedding, text: &str) -> [f32; EMBEDDING_DIM] {
    let mut embeddings = embedder.embed([text], Some(1)).unwrap();
    let embedding = embeddings.pop().expect("missing embedding output");
    embedding
        .try_into()
        .unwrap_or_else(|v: Vec<f32>| panic!("unexpected embedding size: {}", v.len()))
}
