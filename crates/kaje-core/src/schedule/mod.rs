//! Bülten planı: haftalık çizelge, tarihe özel istisnalar, beklenen bülten ve
//! dosya adından bülten/tarih tanıma. Kontrol bilgi amaçlıdır; hiçbir dosyayı
//! engellemez (AGENTS.md kural 7).
//!
//! Bu dosya ortak sözleşmedir (müdür, Faz 2). Alt modüller bu tipleri kullanır;
//! tipleri değiştirmek gerekirse dur ve raporla.

use chrono::{NaiveDate, NaiveTime, Weekday};
use serde::{Deserialize, Serialize};

pub mod automation;
pub mod filename;
pub mod recognize;

pub use filename::{NormalizedName, Token, is_ranking_name, normalize_filename};
pub use recognize::{FileKind, recognize_bulletin, recognize_date};

/// Kalıcı bülten kimliği (ör. "gunun-icinden"). Ad değişse de sabit kalır.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct BulletinId(pub String);

/// Bir bülten tanımı.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bulletin {
    pub id: BulletinId,
    /// Görünen ad, ör. "Günün İçinden".
    pub name: String,
    pub start: NaiveTime,
    /// Bitiş dakikası dahildir: 12:25 biten bülten 12:25:59'a kadar sürer.
    pub end: NaiveTime,
    /// Dosya adında tanıma için ek ifadeler, ör. ["SABAH", "08"]. Kullanıcı düzenler.
    pub aliases: Vec<String>,
}

/// Bir günün bülten listesi (başlangıç saatine göre sıralı tutulur).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct DayPlan {
    pub bulletins: Vec<Bulletin>,
}

/// Haftalık plan: haftanın her günü ayrı düzenlenir (Cumartesi/Pazar dahil).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WeekPlan {
    pub days: Vec<(Weekday, DayPlan)>,
}

/// Tarihe özel istisna: yalnız o tarihi etkiler.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum DateChange {
    /// O gün için yeni bülten ekle.
    Add(Bulletin),
    /// O gün bu bülten yok.
    Remove(BulletinId),
    /// O gün bu bültenin saatini değiştir.
    Reschedule {
        id: BulletinId,
        start: NaiveTime,
        end: NaiveTime,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DateException {
    pub date: NaiveDate,
    pub changes: Vec<DateChange>,
}

/// Belirli bir tarihteki somut bülten yayını.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BulletinSlot {
    pub date: NaiveDate,
    pub bulletin: Bulletin,
}

/// Dosya adından bülten tanıma sonucu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BulletinRecognition {
    Recognized(BulletinId),
    /// Ad birden çok bülteni gösteriyor.
    Ambiguous(Vec<BulletinId>),
    /// Adda bülten bilgisi yok (ör. "04-SUBAT-SIRALAMA").
    Unknown,
}

/// Dosya adından tarih tanıma sonucu. Yıl yoksa çağıranın verdiği yıl kullanılır.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DateRecognition {
    Recognized(NaiveDate),
    Unknown,
}

/// Saat kaynağı; testlerde sabit saat verilir.
pub trait Clock {
    fn now(&self) -> chrono::NaiveDateTime;
}

pub mod expected;
pub mod gate;
mod home;
pub mod model;

pub use expected::{SystemClock, expected_bulletin};
pub use gate::{RankingCheck, ScheduleWarning, check_news_file, check_ranking_file};
pub use home::{
    BulletinNotification, NotificationHistory, Status, bulletin_status, next_bulletin,
    notifications_due,
};
pub use model::{
    PlanError, ScheduleConfig, day_bulletins, default_week_plan, from_toml, to_toml, validate,
};
