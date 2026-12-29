use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ElementId(String);

impl ElementId {
    #[must_use]
    pub fn root(segment: &'static str) -> Self {
        Self(segment.to_string())
    }

    #[must_use]
    pub fn child(&self, segment: &'static str) -> Self {
        Self(format!("{}.{segment}", self.0))
    }

    #[must_use]
    pub fn index(&self, position: usize) -> Self {
        Self(format!("{}.{position}", self.0))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ElementId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::ElementId;

    #[test]
    fn ids_join_segments_with_dots() {
        let id = ElementId::root("details").child("references").index(2);
        assert_eq!(id.as_str(), "details.references.2");
    }
}
