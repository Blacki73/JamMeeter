#[cfg(test)]
mod tests {
    use lm_engine::{Engine, Command};
    use std::sync::Arc;

    #[tokio::test]
    async fn engine_initial_state() {
        let engine = Engine::new(Arc::new(|_| {})).await.unwrap();
        assert!(engine.state().modes.is_empty());
    }
}