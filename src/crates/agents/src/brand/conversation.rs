//! Capabilities of a dialogue, distinct from discovering or launching its
//! engine. A managed writer is not another installed engine or a fallback
//! route. Only a live owner may use its controls.
use super::{Brand, Can, Kind, Way};

impl Brand {
    pub fn start_way(&self, kind: Kind) -> Option<&'static Way> {
        self.engine_of(kind)?.ways(Can::Start).next()
    }

    pub fn conversation(&self, kind: Kind, owned: bool) -> Option<&'static Way> {
        let engine = self.engine_of(kind)?;
        if owned {
            return engine
                .ways
                .iter()
                .find_map(|w| w.managed.or_else(|| w.own.then_some(*w)));
        }
        engine.ways(Can::Idle).find(|w| !w.own)
    }
}

#[cfg(test)]
mod tests {
    use crate::brand::{by_id, pick, Ask, Can::*, Kind, Means, OptionKind, State};

    #[test]
    fn a_managed_writer_does_not_change_the_external_engines() {
        for id in ["claude", "codex"] {
            let brand = by_id(id).unwrap();
            let claude = id == "claude";
            let owner = brand.conversation(Kind::Cli, true).unwrap();
            assert!(owner.options.contains(&OptionKind::Effort));
            assert_eq!(owner.options.contains(&OptionKind::Permission), !claude);
            assert!(!owner.options.contains(&OptionKind::Slash));
            for kind in [Kind::Desktop, Kind::Cli] {
                let engine = brand.engine_of(kind).unwrap();
                let external = brand.conversation(kind, false).unwrap();
                assert_eq!(external.options.contains(&OptionKind::Slash), claude);
                assert_eq!(external.options.contains(&OptionKind::Effort), claude);
                let start = brand.start_way(kind);
                let selectable = !claude || kind == Kind::Cli;
                assert_eq!(start.is_some_and(|w| w.can(StartModel)), selectable);
                assert_eq!(
                    start.is_some_and(|w| w.options.contains(&OptionKind::StartEffort)),
                    selectable
                );
                for what in [Model, Steer, Stop] {
                    let ask = |ours| {
                        pick(
                            brand,
                            Ask {
                                what: &[what],
                                engine: Some(engine.id),
                                ours,
                            },
                            &|_, _| State::Ready,
                        )
                        .means()
                    };
                    assert_eq!(ask(true), Some(Means::Run));
                    assert_eq!(ask(false), claude.then_some(Means::Plugin));
                }
            }
        }
    }
}
