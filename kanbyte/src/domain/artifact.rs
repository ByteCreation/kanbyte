//! Versioned stage artifacts with immutable versions (artifacts-and-todos R1).
//!
//! Each stage ticket owns an artifact (brief, spec, task list, review, test
//! plan, done summary). Versions are immutable once written; regeneration
//! appends a new version and never overwrites.

use super::ticket::Stage;

/// One immutable version of an artifact. Private fields and constructor-only
/// creation make a written version unmodifiable after the fact.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArtifactVersion {
    version: u32,
    content: String,
}

impl ArtifactVersion {
    pub fn new(version: u32, content: impl Into<String>) -> Self {
        Self {
            version,
            content: content.into(),
        }
    }

    pub fn version(&self) -> u32 {
        self.version
    }

    pub fn content(&self) -> &str {
        &self.content
    }
}

pub trait Artifact {
    /// The stage ticket this artifact belongs to.
    fn ticket_reference(&self) -> &str;

    fn stage(&self) -> Stage;

    /// All versions in append order, oldest first.
    fn versions(&self) -> Vec<ArtifactVersion>;

    /// The most recently appended version, if any.
    fn current_version(&self) -> Option<ArtifactVersion> {
        self.versions().pop()
    }

    /// Append a new version. Appends are strictly increasing (1, 2, 3, …);
    /// there is no edit or overwrite path on this trait (artifacts-and-todos R1).
    fn append_version(&mut self, content: &str) -> ArtifactVersion;
}

#[cfg(test)]
mod tests {
    use super::*;

    struct InMemoryArtifact {
        ticket_reference: String,
        stage: Stage,
        versions: Vec<ArtifactVersion>,
    }

    impl InMemoryArtifact {
        fn new(ticket_reference: &str, stage: Stage) -> Self {
            Self {
                ticket_reference: ticket_reference.to_string(),
                stage,
                versions: Vec::new(),
            }
        }
    }

    impl Artifact for InMemoryArtifact {
        fn ticket_reference(&self) -> &str {
            &self.ticket_reference
        }
        fn stage(&self) -> Stage {
            self.stage
        }
        fn versions(&self) -> Vec<ArtifactVersion> {
            self.versions.clone()
        }
        fn append_version(&mut self, content: &str) -> ArtifactVersion {
            let version = ArtifactVersion::new(self.versions.len() as u32 + 1, content);
            self.versions.push(version.clone());
            version
        }
    }

    #[test]
    fn first_version_is_numbered_one() {
        let mut artifact = InMemoryArtifact::new("KB-1", Stage::Brief);

        let version = artifact.append_version("initial brief");

        assert_eq!(version.version(), 1);
        assert_eq!(version.content(), "initial brief");
    }

    #[test]
    fn regeneration_appends_and_never_overwrites() {
        let mut artifact = InMemoryArtifact::new("KB-2", Stage::Spec);
        artifact.append_version("draft spec");

        artifact.append_version("regenerated spec");

        let versions = artifact.versions();
        assert_eq!(versions.len(), 2);
        assert_eq!(versions[0].version(), 1);
        assert_eq!(versions[0].content(), "draft spec");
        assert_eq!(versions[1].version(), 2);
        assert_eq!(versions[1].content(), "regenerated spec");
    }

    #[test]
    fn version_numbers_are_monotonic_without_gaps() {
        let mut artifact = InMemoryArtifact::new("KB-3", Stage::Tasks);

        for index in 1..=4 {
            let version = artifact.append_version("content");
            assert_eq!(version.version(), index);
        }

        let versions = artifact.versions();
        let numbers: Vec<u32> = versions.iter().map(ArtifactVersion::version).collect();
        assert_eq!(numbers, [1, 2, 3, 4]);
    }

    #[test]
    fn current_version_is_the_latest_append() {
        let mut artifact = InMemoryArtifact::new("KB-4", Stage::Review);
        assert_eq!(artifact.current_version(), None);

        artifact.append_version("first review");
        artifact.append_version("second review");

        let current = artifact.current_version().unwrap();
        assert_eq!(current.version(), 2);
        assert_eq!(current.content(), "second review");
    }

    #[test]
    fn artifact_identity_and_stage_are_exposed() {
        let artifact = InMemoryArtifact::new("KB-5", Stage::Test);

        assert_eq!(artifact.ticket_reference(), "KB-5");
        assert_eq!(artifact.stage(), Stage::Test);
        assert!(artifact.versions().is_empty());
    }
}
