pub fn version() -> &'static str {
    env!(
        "CARGO_PKG_VERSION",
        "full version not found (CARGO_PKG_VERSION)"
    )
}

#[cfg(test)]
mod tests {
    use super::version;

    #[test]
    fn core_is_reachable() {
        let v = version();
        assert!(!v.is_empty());
    }
}
