use hackthecart_indexer::batcher::Batcher;
use hackthecart_indexer::document::ProductDocument;

#[tokio::test]
async fn test_batcher_flushes_at_capacity() {
    let (tx, mut rx) = tokio::sync::mpsc::channel(1024);
    let mut b = Batcher::new(2, std::time::Duration::from_secs(60), tx);
    b.push(ProductDocument::stub("a")).await;
    b.push(ProductDocument::stub("b")).await;
    let batch = rx.recv().await.expect("batch");
    assert_eq!(batch.len(), 2);
}

#[tokio::test]
async fn test_batcher_flushes_at_interval() {
    let (tx, mut rx) = tokio::sync::mpsc::channel(1024);
    let mut b = Batcher::new(1000, std::time::Duration::from_millis(50), tx);
    b.push(ProductDocument::stub("a")).await;
    let batch = tokio::time::timeout(std::time::Duration::from_millis(500), rx.recv())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(batch.len(), 1);
}

#[test]
fn test_document_from_row_minimal() {
    let doc = ProductDocument::stub("eg-1");
    assert_eq!(doc.equivalence_group_id, "eg-1");
}
