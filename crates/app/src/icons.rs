use dioxus::prelude::*;

#[component]
fn Icon(path: &'static str) -> Element {
    rsx! {
        svg {
            class: "icon",
            view_box: "0 0 24 24",
            fill: "none",
            stroke: "currentColor",
            stroke_width: "1.8",
            stroke_linecap: "round",
            stroke_linejoin: "round",
            "aria-hidden": "true",
            path { d: path }
        }
    }
}

#[component]
pub fn Folder() -> Element {
    rsx! { Icon { path: "M3 7.5A2.5 2.5 0 0 1 5.5 5h3.6l2.2 2.5h7.2A2.5 2.5 0 0 1 21 10v6.5a2.5 2.5 0 0 1-2.5 2.5h-13A2.5 2.5 0 0 1 3 16.5z" } }
}

#[component]
pub fn Gauge() -> Element {
    rsx! { Icon { path: "M4.6 18a9 9 0 1 1 14.8 0M12 14l4-5M12 14h.01" } }
}

#[component]
pub fn Gear() -> Element {
    rsx! { Icon { path: "M4 7h9M17 7h3M4 17h3M11 17h9M15 4.8v4.4M9 14.8v4.4" } }
}

#[component]
pub fn Back() -> Element {
    rsx! { Icon { path: "M14.5 5.5 8 12l6.5 6.5" } }
}

#[component]
pub fn Sparkle() -> Element {
    rsx! { Icon { path: "M11 4.5 12.8 10l5.7 1.8-5.7 1.9L11 19.5l-1.8-5.8-5.7-1.9L9.200 10zM18.5 3.5v4M16.5 5.5h4" } }
}
