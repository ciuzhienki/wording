//! The chain of each `dioxus` runtime, with the `dioxus` feature: components that read text render again when it changes, and each server request has its own.

use dioxus_core::Runtime;
use dioxus_signals::{GlobalSignal, ReadableExt, Signal};

use crate::Table;

static CHAIN: GlobalSignal<Vec<&'static Table>> = Signal::global(start);

fn start() -> Vec<&'static Table> {
    crate::SHARED.read().unwrap().clone()
}

pub(crate) fn active() -> bool {
    Runtime::try_current().is_some()
}

/// Reads the runtime's chain, which subscribes the component that renders.
pub(crate) fn with<T>(f: impl FnOnce(&[&'static Table]) -> T) -> T {
    f(&CHAIN.read())
}

/// Writes only a different chain, so that a component may call it while it renders.
pub(crate) fn set(chain: &[&'static Table]) {
    let same = {
        let active = CHAIN.peek();
        active.len() == chain.len() && active.iter().zip(chain).all(|(a, b)| std::ptr::eq(*a, *b))
    };
    if !same {
        *CHAIN.write() = chain.to_vec();
    }
}

#[cfg(test)]
mod tests {
    use dioxus::prelude::*;

    use crate::{doc, insert, set, t, table, text};

    /// Renders text in a new runtime with `chain`, as a server request does.
    fn render(chain: &'static [&'static str]) -> String {
        #[component]
        fn Page(chain: &'static [&'static str]) -> Element {
            use_hook(|| set(chain.iter().map(|name| table(name).unwrap()).collect()));
            rsx! {
                p { {t!("Play")} }
                p { {t!("Stop")} }
                p { {doc!("help.md")} }
            }
        }
        let mut dom = VirtualDom::new_with_props(Page, PageProps { chain });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn each_runtime_has_its_own_chain() {
        insert(
            "zh-Hans",
            r#"{"Play": "播放", "help.md": "help.zh-Hans.md"}"#,
        )
        .unwrap();
        insert("acme", r#"{"Play": "Go"}"#).unwrap();
        assert_eq!(
            render(&["zh-Hans"]),
            "<p>播放</p><p>Stop</p><p>help.zh-Hans.md</p>"
        );
        assert_eq!(render(&[]), "<p>Play</p><p>Stop</p><p>help.md</p>");
        assert_eq!(
            render(&["acme", "zh-Hans"]),
            "<p>Go</p><p>Stop</p><p>help.zh-Hans.md</p>",
            "the first table that has the text wins"
        );
        assert_eq!(text("Play"), "Play", "outside a runtime on the server");
    }

    #[test]
    fn a_new_runtime_starts_from_the_global_chain() {
        #[component]
        fn Page() -> Element {
            rsx! { p { {t!("Quit")} } }
        }
        crate::tests::set_global();
        let mut dom = VirtualDom::new(Page);
        dom.rebuild_in_place();
        assert_eq!(dioxus_ssr::render(&dom), "<p>退出</p>");
    }

    #[test]
    fn components_show_a_new_chain() {
        #[component]
        fn Page() -> Element {
            rsx! { p { {t!("Play")} } }
        }
        let zh = insert("zh-Hans-switch", r#"{"Play": "播放"}"#).unwrap();
        let mut dom = VirtualDom::new(Page);
        dom.rebuild_in_place();
        assert_eq!(dioxus_ssr::render(&dom), "<p>Play</p>");
        dom.in_runtime(|| set(vec![zh]));
        dom.render_immediate(&mut dioxus_core::NoOpMutations);
        assert_eq!(dioxus_ssr::render(&dom), "<p>播放</p>");
    }

    #[test]
    fn the_same_chain_renders_nothing_again() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static RENDERS: AtomicUsize = AtomicUsize::new(0);
        #[component]
        fn Page() -> Element {
            RENDERS.fetch_add(1, Ordering::Relaxed);
            rsx! { p { {t!("Play")} } }
        }
        let zh = insert("zh-Hans-same", r#"{"Play": "播放"}"#).unwrap();
        let mut dom = VirtualDom::new(Page);
        dom.rebuild_in_place();
        for (chain, renders) in [(vec![zh], 2), (vec![zh], 2), (Vec::new(), 3)] {
            dom.in_runtime(|| set(chain));
            dom.process_events();
            dom.render_immediate(&mut dioxus_core::NoOpMutations);
            assert_eq!(RENDERS.load(Ordering::Relaxed), renders);
        }
    }

    #[test]
    fn a_parent_sets_the_chain_while_it_renders() {
        static CHINESE: GlobalSignal<bool> = Signal::global(|| false);
        #[component]
        fn Layout() -> Element {
            let zh = insert("zh-Hans-layout", r#"{"Play": "播放"}"#).unwrap();
            set(if CHINESE() { vec![zh] } else { Vec::new() });
            rsx! { Child {} }
        }
        #[component]
        fn Child() -> Element {
            rsx! { p { {t!("Play")} } }
        }
        // As the event loop does: take the writes, then render what they changed.
        let step = |dom: &mut VirtualDom| {
            dom.process_events();
            dom.render_immediate(&mut dioxus_core::NoOpMutations);
        };
        let mut dom = VirtualDom::new(Layout);
        dom.rebuild_in_place();
        assert_eq!(dioxus_ssr::render(&dom), "<p>Play</p>");
        dom.in_runtime(|| *CHINESE.write() = true);
        step(&mut dom);
        step(&mut dom);
        assert_eq!(dioxus_ssr::render(&dom), "<p>播放</p>");
        step(&mut dom);
        assert_eq!(dioxus_ssr::render(&dom), "<p>播放</p>", "settles");
    }
}
