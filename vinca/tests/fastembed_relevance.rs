use vinca::fastembed_relevance::{cosine_similarity, default_embedder, default_reranker};

#[test]
fn fastembed_sanity_checks_text_relevance() {
    let mut embedder = default_embedder();
    let docs = [
        "Paris is the capital city of France.",
        "Rust ownership helps prevent memory bugs.",
        "France's capital is Paris.",
    ];

    let embeddings = embedder
        .embed(["capital of france", docs[0], docs[1], docs[2]], Some(4))
        .expect("embed texts");

    let query = &embeddings[0];
    let relevant_a = cosine_similarity(query, &embeddings[1]);
    let irrelevant = cosine_similarity(query, &embeddings[2]);
    let relevant_b = cosine_similarity(query, &embeddings[3]);

    assert!(
        relevant_a > irrelevant,
        "expected relevant_a={relevant_a} > irrelevant={irrelevant}"
    );
    assert!(
        relevant_b > irrelevant,
        "expected relevant_b={relevant_b} > irrelevant={irrelevant}"
    );

    let mut reranker = default_reranker();
    let reranked = reranker
        .rerank("capital of france", docs, false, Some(3))
        .expect("rerank docs");

    assert_ne!(reranked[0].index, 1, "irrelevant doc should not rank first");
    assert_ne!(reranked[1].index, 1, "irrelevant doc should not rank second");
    assert_eq!(reranked[2].index, 1, "irrelevant doc should rank last");
    assert!(
        reranked[0].score > reranked[2].score,
        "expected top score {} > bottom score {}",
        reranked[0].score,
        reranked[2].score
    );
}
