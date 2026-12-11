//! 豆包品牌定义：展示在设置与额度页中，支持通过 WebSignIn 读取个人订阅与活动赠送额度。
use crate::brand::{Brand, Engine, Kind, Sessions};

pub static BRAND: Brand = Brand {
    id: "doubao",
    name: "豆包",
    engines: &[Engine {
        kind: Kind::Desktop,
        id: "doubao",
        name: "豆包",
        found: &super::DISCOVERY,
        ways: &[],
        fittings: &[],
    }],
    sessions: Sessions::Apart,
    agents: None,
    quota: &["doubao"],
};
