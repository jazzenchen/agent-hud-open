//! The blocks the hover panel has now, and what each kind of block draws.
use super::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(in crate::presentation) enum Kind {
    Quota,
    Balance,
}

impl Kind {
    pub(in crate::presentation) fn widgets(self) -> &'static [&'static str] {
        match self {
            Kind::Quota => WIDGETS,
            Kind::Balance => &["number", "chart"],
        }
    }
    pub(super) fn default_widget(self) -> &'static str {
        self.widgets()[0]
    }
    /// The widget that draws a block a layout asks to draw with `asked`.
    pub(in crate::presentation) fn widget(self, asked: Option<&str>) -> &'static str {
        asked
            .and_then(|asked| self.widgets().iter().find(|w| **w == asked).copied())
            .unwrap_or(self.default_widget())
    }
    pub(super) fn takes_countdown(self) -> bool {
        self == Kind::Quota
    }
    pub(super) fn takes_columns(self, widget: &str) -> bool {
        self == Kind::Quota && widget == "number"
    }
    pub(super) fn takes_ring_size(self, widget: &str) -> bool {
        self == Kind::Quota && (widget == "rings" || widget == "segments")
    }
    pub(super) fn takes_half(self, widget: &str) -> bool {
        widget != "bar"
    }
    pub(super) fn takes_period(self, widget: &str) -> bool {
        (self == Kind::Quota && widget == "chart") || self == Kind::Balance
    }
}

/// One block the hover panel has now.
pub(in crate::presentation) struct Block {
    pub key: String,
    pub kind: Kind,
    /// Its rows' keys as get_hud lists them, in default order.
    pub rows: Vec<String>,
    /// Every key a hidden row can be named by (src/packages/hud/src/model.ts
    /// `quotaRowMatches`).
    pub aliases: Vec<String>,
    /// Its accounts' ids and names, in the order drawn.
    pub accounts: Vec<(String, Option<String>)>,
}

/// The blocks the panel has, in its default order: a quota block per vendor in row
/// order, then detected clients without balances, then a block per API vendor, as
/// src/packages/hud/src/HoverPanel.tsx draws them.
pub(in crate::presentation) fn present_blocks(snapshot: &Value) -> Vec<Block> {
    let mut blocks: Vec<Block> = vec![];
    fn entry<'a>(blocks: &'a mut Vec<Block>, key: &str, kind: Kind) -> &'a mut Block {
        let index = match blocks.iter().position(|b| b.key == key) {
            Some(index) => index,
            None => {
                blocks.push(Block {
                    key: key.to_owned(),
                    kind,
                    rows: vec![],
                    aliases: vec![],
                    accounts: vec![],
                });
                blocks.len() - 1
            }
        };
        &mut blocks[index]
    }
    for quota in snapshot["quotas"].as_array().into_iter().flatten() {
        let block = entry(
            &mut blocks,
            quota["vendor"].as_str().unwrap_or("unknown"),
            Kind::Quota,
        );
        let id = quota["id"].as_str().unwrap_or("");
        let window_key = quota["windowKey"].as_str().unwrap_or("");
        let legacy = quota["legacyWindowId"].as_str().unwrap_or("");
        let primary = if !window_key.is_empty() {
            window_key
        } else if !legacy.is_empty() {
            legacy
        } else {
            id
        };
        push_unique(&mut block.rows, primary);
        push_unique(&mut block.aliases, id);
        push_unique(&mut block.aliases, window_key);
        push_unique(&mut block.aliases, legacy);
        if let Some(account) = quota["accountId"].as_str() {
            if let Some(window) = legacy.strip_prefix(&format!("{account}/")) {
                push_unique(&mut block.aliases, window);
            }
        }
        let account = quota["accountId"]
            .as_str()
            .or_else(|| quota["account"].as_str())
            .unwrap_or("unassigned");
        if !block.accounts.iter().any(|(id, _)| id == account) {
            // A row for several accounts carries the name of none of them.
            let name = quota["account"]
                .as_str()
                .filter(|_| quota["merged"] != true)
                .map(str::to_owned);
            block.accounts.push((account.to_owned(), name));
        }
        // The accounts a merged row stands for stay the block's own, with
        // the keys of their rows: a layout names and hides them as before.
        for part in quota["parts"]
            .as_array()
            .filter(|_| quota["merged"] == true)
            .into_iter()
            .flatten()
        {
            let Some(account) = part["accountId"].as_str() else {
                continue;
            };
            for key in ["id", "windowKey", "legacyWindowId"] {
                push_unique(&mut block.aliases, part[key].as_str().unwrap_or(""));
            }
            if let Some(window) = part["legacyWindowId"]
                .as_str()
                .and_then(|legacy| legacy.strip_prefix(account)?.strip_prefix('/'))
            {
                push_unique(&mut block.aliases, window);
            }
            if !block.accounts.iter().any(|(id, _)| id == account) {
                let name = part["account"].as_str().map(str::to_owned);
                block.accounts.push((account.to_owned(), name));
            }
        }
    }
    for provider in snapshot["providers"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|provider| provider["detected"] == true && provider["enabled"] == true)
    {
        if let Some(id) = provider["id"].as_str().filter(|id| !id.is_empty()) {
            let has_balance = snapshot["billing"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|balance| mark(balance["vendor"].as_str().unwrap_or("")) == mark(id));
            if !has_balance {
                entry(&mut blocks, id, Kind::Quota);
            }
        }
    }
    for balance in snapshot["billing"].as_array().into_iter().flatten() {
        let key = format!("api:{}", balance["vendor"].as_str().unwrap_or("unknown"));
        let block = entry(&mut blocks, &key, Kind::Balance);
        if let Some(id) = balance["id"].as_str().filter(|id| !id.is_empty()) {
            push_unique(&mut block.rows, id);
        }
        let id = balance["accountId"]
            .as_str()
            .or_else(|| balance["id"].as_str())
            .unwrap_or("");
        if !id.is_empty() && !block.accounts.iter().any(|(old, _)| old == id) {
            let name = balance["label"].as_str().map(str::to_owned);
            block.accounts.push((id.to_owned(), name));
        }
    }
    blocks
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vendors::merged_fixture;

    /// A block whose accounts show as one still has those accounts, and its
    /// rows the keys their own rows had: a layout that names an account or
    /// one of its windows is taken as before.
    #[test]
    fn a_merged_row_keeps_its_accounts_and_their_keys_in_the_block() {
        let snapshot = serde_json::json!({"quotas": merged_fixture::merged()});
        let blocks = present_blocks(&snapshot);
        let block = &blocks[0];
        assert_eq!(block.rows, ["claude-session", "claude-weekly"]);
        let accounts: Vec<_> = block.accounts.iter().map(|(id, _)| id.as_str()).collect();
        assert_eq!(accounts, ["claude:merged", "account:desk", "account:code"]);
        assert_eq!(block.accounts[0].1, None, "the merged row has no one name");
        assert_eq!(block.accounts[1].1.as_deref(), Some("desk@example.com"));
        for key in [
            "claude-session",
            "account:code/claude-session",
            "claude:code-hash:claude-weekly",
            "claude:merged/claude-weekly",
        ] {
            assert!(block.aliases.iter().any(|alias| alias == key), "{key}");
        }
    }
}
