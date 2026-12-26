//! ChatGPT's tiers that Codex spends (chatgpt.com/pricing and
//! openai.com/index/premium-seats-chatgpt-business, checked as of
//! `plans::CHECKED`). The reader reports the plan type its limits name:
//! `free`, `plus`, `prolite` for Pro 10x (Pro 100) and `pro` for Pro 20x
//! (Pro 200), among others.
//!
//! ChatGPT Business is sold per seat and one account holds one: `team` is a
//! Standard seat and `self_serve_business_prolite` a Premium seat, which
//! allows five times a Standard seat's Codex usage (Codex's own client
//! calls them Business and Business Premium). Seats are a lineup of their
//! own, chosen by the workspace. `business` is Enterprise in Codex's client;
//! Enterprise, Edu and usage-based seats are priced by quote or by use and
//! stay unpriced.
use crate::plans::{Catalog, Plan};

/// ChatGPT Business seats.
const BUSINESS: &str = "business";

pub static CATALOG: Catalog = Catalog {
    provider: "codex",
    vendor: Some("OpenAI"),
    plans: &[
        Plan {
            id: "codex.plus",
            name: "Plus",
            monthly_usd: 20.0,
            multiple: Some(1.0),
            short_multiple: None,
            spellings: &["plus"],
            lineup: "",
        },
        Plan {
            id: "codex.business",
            name: "Business",
            monthly_usd: 25.0,
            multiple: Some(1.0),
            short_multiple: None,
            spellings: &["team"],
            lineup: BUSINESS,
        },
        Plan {
            id: "codex.pro5x",
            // OpenAI doubled Pro 100's Work and Codex allowance in November
            // 2026, from five times Plus to ten; the id stays as shipped.
            name: "Pro 10x",
            monthly_usd: 100.0,
            multiple: Some(10.0),
            short_multiple: None,
            spellings: &["prolite", "pro5x"],
            lineup: "",
        },
        Plan {
            id: "codex.businesspremium",
            name: "Business Premium",
            monthly_usd: 125.0,
            multiple: Some(5.0),
            short_multiple: None,
            spellings: &["selfservebusinessprolite"],
            lineup: BUSINESS,
        },
        Plan {
            id: "codex.pro20x",
            name: "Pro 20x",
            monthly_usd: 200.0,
            multiple: Some(20.0),
            short_multiple: None,
            spellings: &["pro", "pro20x"],
            lineup: "",
        },
    ],
    free: &["free"],
};
