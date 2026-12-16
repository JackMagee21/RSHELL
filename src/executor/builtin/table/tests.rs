use super::*;
use std::collections::HashSet;

#[test]
fn no_name_belongs_to_two_builtins() {
    let mut seen = HashSet::new();
    for name in all_names() {
        assert!(seen.insert(name), "duplicate builtin name: {name}");
    }
}

#[test]
fn lookup_finds_main_names_and_aliases() {
    assert_eq!(lookup("ls").unwrap().names[0], "ls");
    assert_eq!(lookup("cls").unwrap().names[0], "clear");
    assert_eq!(lookup("[").unwrap().names[0], "test");
    assert_eq!(lookup(".").unwrap().names[0], "source");
    assert_eq!(lookup("mini").unwrap().names[0], "mini");
}

#[test]
fn every_category_has_a_builtin_and_is_listed() {
    for category in Category::ALL {
        assert!(
            in_category(category).next().is_some(),
            "{category:?} has no builtins"
        );
    }
    for builtin in BUILTINS {
        assert!(Category::ALL.contains(&builtin.category));
    }
}

#[test]
fn help_topic_names_are_unique() {
    let mut seen = HashSet::new();
    for category in Category::ALL {
        for topic in category.topics() {
            assert!(seen.insert(*topic), "duplicate help topic: {topic}");
        }
    }
    for reserved in ["overview", "help", "scripting", "script", "all"] {
        assert!(!seen.contains(reserved), "topic clashes with {reserved}");
    }
}

#[test]
fn every_builtin_has_help_text() {
    for builtin in BUILTINS {
        assert!(!builtin.names.is_empty());
        assert!(
            !builtin.usage.is_empty(),
            "{} has no usage",
            builtin.names[0]
        );
        assert!(
            !builtin.summary.is_empty(),
            "{} has no summary",
            builtin.names[0]
        );
    }
}

// ── Failure cases

#[test]
fn lookup_rejects_unknown_and_empty_names() {
    assert!(lookup("totally-not-a-command").is_none());
    assert!(lookup("").is_none());
    assert!(!is_builtin("LS"), "lookup is case-sensitive");
}

#[test]
fn help_accepts_every_topic_and_rejects_unknown() {
    use crate::executor::builtin::core::builtin_help_topic;
    let help = |topic: &str| builtin_help_topic(&["help".to_string(), topic.to_string()]);
    for category in Category::ALL {
        for topic in category.topics() {
            assert_eq!(help(topic), 0, "help {topic}");
        }
    }
    for topic in ["overview", "scripting", "all"] {
        assert_eq!(help(topic), 0, "help {topic}");
    }
    assert_eq!(help("no-such-topic"), 1);
}
