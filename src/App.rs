use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use dioxus::desktop::{Config, WindowBuilder, window};
use dioxus::prelude::*;

use crate::Accessor::{get_access_card_from_pos, get_pos_from_access_card};
use crate::Comms::{uid_to_archetype, uid_to_callsign};
use crate::Environ::Environ;
use crate::GameOutcome::GameOutcome;
use crate::Inbox::Inbox;
use crate::LogAction::LogAction;
use crate::Position::Position;
use crate::Type::Type;
use crate::profile::{
    GENERATOR_OUTPUT_PER_TICK, HEIGHT, MAIN_ROOM_X, MAIN_ROOM_Y, OPERATOR_UID,
    SHRIEKER_UPKEEP_PER_TICK, WIDTH,
};

const MAX_FEED_ENTRIES: usize = 250;

#[derive(Clone, Copy, PartialEq, Eq)]
enum LoreTone {
    Red,
    Gold,
    Green,
}

struct LoreLine {
    tone: LoreTone,
    text: &'static str,
}

const BRIEFING_LINES: &[LoreLine] = &[
    LoreLine {
        tone: LoreTone::Red,
        text: "[01 // INCIDENT LOG — KESTREL-OAKHAVEN SUB-LEVEL 04]",
    },
    LoreLine {
        tone: LoreTone::Red,
        text: "Five years ago, an acoustic disaster tore through the Menicilain Array. A costly mistake that one.",
    },
    LoreLine {
        tone: LoreTone::Red,
        text: "The conglomerate [Redacted] expunged most records, and eliminated most people knowing of that.",
    },
    LoreLine {
        tone: LoreTone::Red,
        text: "But as you yourself know, the underworld has ears. In the air, in the ground, in the very mind you so desire to hide.",
    },
    LoreLine {
        tone: LoreTone::Red,
        text: "700 estimated dead, with the rest transformed into anomalies that hunts the facility",
    },
    LoreLine {
        tone: LoreTone::Red,
        text: "Too late to deal with the disaster, or let's say too costly, the [Redacted] shut off the Array hoping they would dissapear with the coming years.",
    },
    LoreLine {
        tone: LoreTone::Gold,
        text: "[02 // CONTRACTOR ORDER — GRID BREAKER]",
    },
    LoreLine {
        tone: LoreTone::Gold,
        text: "Remember the mission? Hijack Sub-Level 04's power and destroy all shriekers.",
    },
    LoreLine {
        tone: LoreTone::Gold,
        text: "Remember, you are not the only one sentient there. You may be more sentient but you are also stupid enough to anger the Morsies.",
    },
    LoreLine {
        tone: LoreTone::Gold,
        text: "The jailbroken AI's have their own politicics, own war, a cold war if you will. Whether they remain or die is of no consequence to us.",
    },
    LoreLine {
        tone: LoreTone::Gold,
        text: "We just want the facility.",
    },
    LoreLine {
        tone: LoreTone::Green,
        text: "[03 // MISSION — TASK FORCE SABLE-9 INFILTRATION]",
    },
    LoreLine {
        tone: LoreTone::Green,
        text: "Breachers wait at the airlock awaiting when you shall disable all shriekers.",
    },
    LoreLine {
        tone: LoreTone::Green,
        text: "Maintain integrity, have power above 0.0, and shut down the shriekers for atleast 500 hours, after which they auto-destruct.",
    },
    LoreLine {
        tone: LoreTone::Green,
        text: "Or just holdout for 7000 hours before the EM shock destroys every single AI, and shrieker.",
    },
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum ActiveTab {
    Console,
    Logs,
    Comms,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum EnlargedPanel {
    None,
    Console,
    Radar,
    Telemetry,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum DetachedMode {
    Logs,
    Comms,
    Radar,
}

#[derive(Clone, Debug)]
enum FeedEntry {
    OperatorCmd(String),
    LogLine {
        tag: String,
        body: String,
    },
    MsgLine {
        kind: String,
        sender: u64,
        recipient: u64,
        info: String,
        is_hostile: bool,
        is_wiretap: bool,
    },
    TermLine(String),
    SystemAlert(String),
    CyberStormAlert(String),
    TickDigest {
        tick: u64,
        fac_pct: f64,
        net_power: f64,
        doors: usize,
        power: usize,
        shriekers: usize,
        repairs: usize,
        messages: usize,
        damaged_sectors: usize,
        headline: String,
    },
}

#[derive(Clone, Default)]
struct RadarTileSnap {
    x: u16,
    y: u16,
    classes: &'static str,
    glyph: &'static str,
    title: String,
}

#[derive(Clone, Default)]
struct MonitorSnapshot {
    tick: u64,
    elec: f64,
    net_power: f64,
    fac_pct: f64,
    glue: u32,
    silence_streak: u64,
    wiretap_on: bool,
    logs: Vec<(String, String)>,
    comms: Vec<(String, String, bool)>,
    shrieker_lines: Vec<String>,
    radar: Vec<RadarTileSnap>,
}

#[derive(Clone, Default)]
struct SharedMonitor(Arc<Mutex<MonitorSnapshot>>);

impl PartialEq for SharedMonitor {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

const STYLE_CSS: &str = r#"
* {
    box-sizing: border-box;
    margin: 0;
    padding: 0;
}

html, body, #main {
    width: 100vw;
    height: 100vh;
    overflow: hidden;
    background-color: #070809;
    color: #d1d5db;
    font-family: 'JetBrains Mono', 'Fira Code', 'Courier New', monospace;
    user-select: text;
}

.briefing-screen {
    position: fixed;
    inset: 0;
    z-index: 1000;
    background: radial-gradient(circle at 50% 45%, #14171a 0%, #090a0c 78%, #040506 100%);
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 24px;
}

.briefing-screen::before {
    content: "";
    position: fixed;
    inset: 0;
    background: repeating-linear-gradient(
        to bottom,
        rgba(0, 0, 0, 0) 0px,
        rgba(0, 0, 0, 0) 2px,
        rgba(0, 0, 0, 0.30) 3px,
        rgba(0, 0, 0, 0.40) 4px
    );
    pointer-events: none;
}

.briefing-box {
    position: relative;
    width: 100%;
    max-width: 960px;
    height: 82vh;
    background: #0b0d10;
    border: 1px solid #252a32;
    box-shadow: 0 0 42px rgba(0, 0, 0, 0.94), inset 0 0 24px rgba(0, 0, 0, 0.8);
    border-radius: 6px;
    padding: 24px 28px;
    display: flex;
    flex-direction: column;
    gap: 16px;
}

.briefing-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    border-bottom: 1px solid #1e232a;
    padding-bottom: 12px;
    font-size: 12px;
    letter-spacing: 0.1em;
    flex-shrink: 0;
}

.type-stream {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    background: #08090b;
    border: 1px solid #1b1f25;
    border-radius: 4px;
    padding: 16px 20px;
    padding-right: 12px;
    display: flex;
    flex-direction: column;
    gap: 8px;
    font-size: 13px;
    line-height: 1.58;
}

.type-stream::-webkit-scrollbar,
.stream-box::-webkit-scrollbar,
.side-pane::-webkit-scrollbar,
.detached-list::-webkit-scrollbar {
    width: 7px;
}

.type-stream::-webkit-scrollbar-track,
.stream-box::-webkit-scrollbar-track,
.side-pane::-webkit-scrollbar-track,
.detached-list::-webkit-scrollbar-track {
    background: #07080a;
}

.type-stream::-webkit-scrollbar-thumb,
.stream-box::-webkit-scrollbar-thumb,
.side-pane::-webkit-scrollbar-thumb,
.detached-list::-webkit-scrollbar-thumb {
    background: #2b303a;
    border-radius: 3px;
}

.lore-red { color: #ef4444; text-shadow: 0 0 7px rgba(239, 68, 68, 0.32); }
.lore-gold { color: #fbbf24; text-shadow: 0 0 7px rgba(251, 191, 36, 0.28); }
.lore-green { color: #34d399; text-shadow: 0 0 7px rgba(52, 211, 153, 0.32); }

.type-cursor {
    display: inline-block;
    width: 8px;
    height: 14px;
    background: #34d399;
    margin-left: 3px;
    vertical-align: middle;
}

.briefing-footer {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 12px;
    padding-top: 8px;
    border-top: 1px solid #1e232a;
    flex-shrink: 0;
}

.briefing-actions {
    display: flex;
    gap: 10px;
    align-items: center;
}

.skip-btn {
    background: #111418;
    border: 1px solid #2b303a;
    color: #fbbf24;
    font-family: inherit;
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.08em;
    padding: 8px 14px;
    border-radius: 4px;
    cursor: pointer;
}

.skip-btn:hover { border-color: #fbbf24; }

.launch-btn {
    background: rgba(52, 211, 153, 0.12);
    border: 1px solid #34d399;
    color: #34d399;
    font-family: inherit;
    font-size: 12px;
    font-weight: 700;
    letter-spacing: 0.1em;
    padding: 9px 18px;
    border-radius: 4px;
    cursor: pointer;
}

.launch-btn:hover { background: rgba(52, 211, 153, 0.24); }

.crt-wrapper {
    position: relative;
    width: 100vw;
    height: 100vh;
    display: flex;
    flex-direction: column;
    background: radial-gradient(circle at 48% 45%, #111316 0%, #090a0c 82%, #050607 100%);
    padding: 14px 18px;
    gap: 12px;
}

.crt-wrapper::before {
    content: "";
    position: fixed;
    inset: 0;
    background: repeating-linear-gradient(
        to bottom,
        rgba(0, 0, 0, 0) 0px,
        rgba(0, 0, 0, 0) 2px,
        rgba(0, 0, 0, 0.28) 3px,
        rgba(0, 0, 0, 0.36) 4px
    );
    pointer-events: none;
    z-index: 999;
}

.crt-wrapper::after {
    content: "";
    position: fixed;
    inset: 0;
    box-shadow: inset 0 0 95px rgba(0, 0, 0, 0.92);
    pointer-events: none;
    z-index: 998;
}

.screen-glitch { animation: physical-glitch 0.28s steps(2, end); }
.storm-glitch { animation: storm-tear 0.5s steps(3, end); filter: contrast(1.2) hue-rotate(-14deg); }

@keyframes physical-glitch {
    0% { transform: translate(0, 0) skewX(0deg); }
    25% { transform: translate(-4px, 1px) skewX(-1.2deg); }
    50% { transform: translate(5px, -1px) skewX(1.5deg); }
    75% { transform: translate(-2px, 0); }
    100% { transform: translate(0, 0) skewX(0deg); }
}

@keyframes storm-tear {
    0% { transform: translate(0, 0); }
    20% { transform: translate(-8px, 2px) skewX(-2.5deg); }
    40% { transform: translate(9px, -2px) skewX(3deg); }
    60% { transform: translate(-6px, -1px) skewX(-1.5deg); }
    80% { transform: translate(6px, 1px) skewX(1.5deg); }
    100% { transform: translate(0, 0); }
}

@keyframes text-glitch {
    0%, 94%, 100% { transform: translate(0, 0); text-shadow: 0 0 6px rgba(251, 191, 36, 0.3); }
    96% { transform: translate(-1px, 0); text-shadow: 1px 0 #ef4444, -1px 0 #34d399; }
    98% { transform: translate(1px, 0); text-shadow: -1px 0 #ef4444, 1px 0 #34d399; }
}

@keyframes danger-pulse {
    0%, 100% { border-color: #7f1d1d; box-shadow: inset 0 0 20px rgba(220, 38, 38, 0.14); }
    50% { border-color: #ef4444; box-shadow: inset 0 0 32px rgba(239, 68, 68, 0.25); }
}

.glitch-active { animation: text-glitch 10s infinite; }

.top-bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 10px 16px;
    background: #0c0e11;
    border: 1px solid #22262c;
    border-radius: 6px;
    flex-shrink: 0;
}

.top-left {
    display: flex;
    align-items: center;
    gap: 14px;
}

.rec-badge {
    display: flex;
    align-items: center;
    gap: 7px;
    color: #ef4444;
    font-size: 12px;
    font-weight: 700;
    letter-spacing: 0.12em;
}

.rec-dot {
    width: 9px;
    height: 9px;
    border-radius: 50%;
    background: #ef4444;
    box-shadow: 0 0 8px #ef4444;
}

.header-title {
    color: #9ca3af;
    font-size: 12px;
    letter-spacing: 0.08em;
}

.top-right {
    display: flex;
    align-items: center;
    gap: 12px;
}

.glue-pill {
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.08em;
    padding: 4px 10px;
    border-radius: 4px;
    color: #fbbf24;
    background: rgba(251, 191, 36, 0.10);
    border: 1px solid rgba(251, 191, 36, 0.4);
}

.turn-badge {
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.08em;
    padding: 4px 10px;
    border-radius: 4px;
}

.turn-badge.ready {
    color: #34d399;
    background: rgba(16, 185, 129, 0.12);
    border: 1px solid rgba(52, 211, 153, 0.45);
}

.turn-badge.busy {
    color: #fbbf24;
    background: rgba(245, 158, 11, 0.14);
    border: 1px solid rgba(251, 191, 36, 0.5);
}

.tick-counter {
    color: #fbbf24;
    font-size: 14px;
    font-weight: 700;
    letter-spacing: 0.1em;
}

.workspace {
    flex: 1;
    min-height: 0;
    display: flex;
    gap: 14px;
}

.terminal-pane {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    background: #0b0d10;
    border: 1px solid #22262c;
    border-radius: 6px;
    padding: 14px 18px;
}

.terminal-pane.critical { animation: danger-pulse 2s infinite; }

.pane-subbar {
    display: flex;
    justify-content: space-between;
    align-items: center;
    flex-wrap: wrap;
    gap: 8px;
    font-size: 11px;
    color: #7b828e;
    letter-spacing: 0.08em;
    padding-bottom: 10px;
    border-bottom: 1px solid #1b1f24;
    margin-bottom: 10px;
    flex-shrink: 0;
}

.filter-group {
    display: flex;
    align-items: center;
    gap: 5px;
}

.filter-pill {
    background: #101317;
    border: 1px solid #242930;
    color: #7b828e;
    font-family: inherit;
    font-size: 10px;
    font-weight: 700;
    padding: 3px 9px;
    border-radius: 3px;
    cursor: pointer;
    letter-spacing: 0.06em;
}

.filter-pill:hover { border-color: #fbbf24; color: #e5e7eb; }

.filter-pill.active {
    background: rgba(251, 191, 36, 0.14);
    border-color: #fbbf24;
    color: #fbbf24;
}

.subbar-right {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-wrap: wrap;
}

.wiretap-btn {
    background: #101317;
    border: 1px solid #262b33;
    color: #8b93a0;
    font-family: inherit;
    font-size: 10px;
    font-weight: 700;
    letter-spacing: 0.07em;
    padding: 3px 8px;
    border-radius: 4px;
    cursor: pointer;
}

.wiretap-btn:hover { border-color: #fbbf24; color: #fbbf24; }

.wiretap-btn.active {
    background: rgba(245, 158, 11, 0.14);
    border-color: #f59e0b;
    color: #fbbf24;
}

.stream-box {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 7px;
    padding-right: 8px;
    font-size: 13px;
    line-height: 1.52;
}

.op-cmd-line {
    color: #34d399;
    background: rgba(16, 185, 129, 0.09);
    border-left: 3px solid #10b981;
    padding: 5px 10px;
    font-weight: 700;
    letter-spacing: 0.04em;
}

.digest-end-card {
    display: flex;
    flex-direction: column;
    gap: 5px;
    background: #111418;
    border: 1px solid #282d36;
    border-left: 3px solid #fbbf24;
    border-radius: 4px;
    padding: 8px 12px;
    margin-top: 2px;
    margin-bottom: 6px;
    font-size: 11px;
    color: #9ca3af;
}

.digest-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 8px;
}

.digest-heading {
    color: #fbbf24;
    font-weight: 700;
    letter-spacing: 0.06em;
}

.digest-headline {
    color: #e5e7eb;
    font-size: 12px;
}

.digest-summary {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
}

.d-green { color: #34d399; font-weight: 700; }
.d-amber { color: #fbbf24; font-weight: 700; }
.d-red { color: #f87171; font-weight: 700; }

.tag-log { color: #34d399; font-weight: 700; }
.log-body { color: #e5e7eb; }
.tag-msg-warn { color: #fbbf24; font-weight: 700; }
.tag-msg-hostile { color: #f87171; font-weight: 700; }
.quote-warn { color: #fde68a; font-style: italic; }
.quote-hostile { color: #fca5a5; font-style: italic; }

.sys-alert {
    color: #fca5a5;
    background: rgba(127, 29, 29, 0.24);
    border-left: 3px solid #ef4444;
    padding: 4px 10px;
    font-size: 12px;
    letter-spacing: 0.05em;
}

.storm-alert {
    color: #fde68a;
    background: rgba(146, 64, 14, 0.26);
    border-left: 3px solid #f59e0b;
    padding: 5px 10px;
    font-size: 12px;
    font-weight: 700;
    letter-spacing: 0.06em;
}

.term-output {
    color: #b0b7c2;
    white-space: pre-wrap;
}

.prompt-row {
    display: flex;
    align-items: center;
    gap: 10px;
    padding-top: 12px;
    margin-top: 10px;
    border-top: 1px solid #1d2127;
    flex-shrink: 0;
}

.prompt-prefix {
    color: #34d399;
    font-size: 13px;
    font-weight: 700;
    white-space: nowrap;
}

.prompt-input {
    flex: 1;
    background: transparent;
    border: none;
    outline: none;
    color: #f3f4f6;
    caret-color: #34d399;
    font-family: inherit;
    font-size: 13px;
}

.side-pane {
    width: 410px;
    flex-shrink: 0;
    display: flex;
    flex-direction: column;
    gap: 10px;
    background: #0b0d10;
    border: 1px solid #22262c;
    border-radius: 6px;
    padding: 14px 16px;
    overflow-y: auto;
}

.metric-block {
    background: #0f1216;
    border: 1px solid #1f232a;
    border-radius: 5px;
    padding: 10px 12px;
}

.metric-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 6px;
    font-size: 11px;
    margin-bottom: 7px;
    letter-spacing: 0.05em;
}

.metric-label { color: #8b93a0; }
.metric-val-green { color: #34d399; font-weight: 700; }
.metric-val-amber { color: #fbbf24; font-weight: 700; }
.metric-val-red { color: #f87171; font-weight: 700; }

.bar-track {
    width: 100%;
    height: 8px;
    background: #171a20;
    border-radius: 3px;
    overflow: hidden;
}

.bar-fill-elec {
    height: 100%;
    background: linear-gradient(90deg, #059669 0%, #34d399 100%);
}

.bar-fill-integrity {
    height: 100%;
    background: linear-gradient(90deg, #d97706 0%, #ef4444 100%);
}

.objectives-box {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
    font-size: 11px;
}

.obj-card {
    background: #0f1216;
    border: 1px solid #1f232a;
    border-radius: 5px;
    padding: 8px 10px;
}

.obj-title {
    color: #747c88;
    font-size: 10px;
    margin-bottom: 3px;
}

.obj-value {
    color: #e5e7eb;
    font-weight: 700;
    font-size: 13px;
}

.radar-box {
    background: #090b0e;
    border: 1px solid #1f232a;
    border-radius: 5px;
    padding: 10px;
    display: flex;
    flex-direction: column;
    gap: 8px;
}

.radar-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    font-size: 11px;
    color: #7c8490;
    gap: 6px;
}

.radar-tools { display: flex; gap: 5px; }

.radar-grid {
    display: grid;
    grid-template-columns: repeat(16, minmax(0, 1fr));
    grid-template-rows: repeat(16, minmax(0, 1fr));
    gap: 2px;
    width: 100%;
    aspect-ratio: 1 / 1;
}

.cell {
    width: 100%;
    height: 100%;
    min-width: 0;
    min-height: 0;
    overflow: hidden;
    border: 1px solid #1e2229;
    background: #0d1014;
    border-radius: 2px;
    cursor: pointer;
    display: flex;
    align-items: center;
    justify-content: center;
    font-family: inherit;
    font-size: 8px;
    line-height: 1;
    font-weight: 700;
    color: #6b7280;
    padding: 0;
}

.cell:hover { border-color: #fbbf24; filter: brightness(1.25); }
.cell.owned { background: #0c1f19; border-color: #065f46; color: #34d399; }
.cell.main-room { background: #102a22; border-color: #34d399; color: #6ee7b7; }
.cell.generator { background: #211909; border-color: #92400e; color: #fbbf24; }
.cell.scuffed { background: #1c160e; border-color: #78350f; }
.cell.critical-dmg { background: #290b0e; border-color: #dc2626; color: #fca5a5; }
.cell.destroyed { background: #0c0506; border-color: #450a0a; color: #7f1d1d; }
.cell.outage { background: #07080a; border-color: #16181d; color: #4b5563; }
.cell.has-shrieker { border-color: #f59e0b; color: #fde68a; }
.cell.has-anomaly { background: #330b11; border-color: #ef4444; color: #fca5a5; }
.cell.selected { outline: 1.5px solid #fbbf24; outline-offset: -1px; z-index: 2; }

.legend-row {
    display: flex;
    flex-wrap: wrap;
    gap: 7px;
    font-size: 10px;
    color: #747c88;
}

.mini-btn-row { display: flex; gap: 6px; }

.mini-btn {
    flex: 1;
    background: #101317;
    border: 1px solid #242930;
    color: #9ca3af;
    font-family: inherit;
    font-size: 10px;
    padding: 5px 6px;
    border-radius: 4px;
    cursor: pointer;
}

.mini-btn:hover { border-color: #fbbf24; color: #fbbf24; }

.outcome-banner {
    padding: 10px 14px;
    border-radius: 5px;
    background: #220a0d;
    border: 1px solid #ef4444;
    color: #fca5a5;
    font-size: 12px;
    font-weight: 700;
    letter-spacing: 0.08em;
    text-align: center;
}

.footer-bar {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 8px 14px;
    background: #0c0e11;
    border: 1px solid #22262c;
    border-radius: 6px;
    font-size: 11px;
    letter-spacing: 0.08em;
    flex-shrink: 0;
}

.footer-left { color: #6b7280; }
.footer-actions { display: flex; gap: 10px; align-items: center; }

.footer-link {
    background: none;
    border: none;
    color: #fbbf24;
    font-family: inherit;
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.08em;
    cursor: pointer;
}

.footer-link:hover { text-decoration: underline; }

.footer-step {
    background: rgba(52, 211, 153, 0.12);
    border: 1px solid rgba(52, 211, 153, 0.5);
    color: #34d399;
    font-family: inherit;
    font-size: 11px;
    font-weight: 700;
    padding: 6px 14px;
    border-radius: 4px;
    cursor: pointer;
    letter-spacing: 0.08em;
}

.footer-step:hover:not(:disabled) { background: rgba(52, 211, 153, 0.24); }
.footer-step:disabled { opacity: 0.4; cursor: not-allowed; }

.enlarge-modal {
    position: fixed;
    inset: 18px;
    z-index: 950;
    background: #0b0d10;
    border: 1px solid #fbbf24;
    box-shadow: 0 0 60px rgba(0, 0, 0, 0.96);
    border-radius: 6px;
    padding: 18px 22px;
    display: flex;
    flex-direction: column;
    gap: 12px;
}

.enlarge-radar-wrap {
    flex: 1;
    min-height: 0;
    display: flex;
    align-items: center;
    justify-content: center;
}

.enlarge-radar-grid {
    display: grid;
    grid-template-columns: repeat(16, minmax(0, 1fr));
    grid-template-rows: repeat(16, minmax(0, 1fr));
    gap: 3px;
    height: 100%;
    max-height: 68vh;
    aspect-ratio: 1 / 1;
}

.enlarge-radar-grid .cell { font-size: 11px; }

.detached-wrap {
    width: 100vw;
    height: 100vh;
    background: #090a0c;
    color: #d1d5db;
    padding: 14px 16px;
    display: flex;
    flex-direction: column;
    gap: 12px;
}

.detached-panel {
    flex: 1;
    min-height: 0;
    background: #0b0d10;
    border: 1px solid #22262c;
    border-radius: 6px;
    padding: 14px;
    display: flex;
    flex-direction: column;
    gap: 8px;
}

.detached-list {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 7px;
    font-size: 13px;
    line-height: 1.52;
}
"#;

#[component]
fn DetachedMonitorWindow(shared: SharedMonitor, mode: DetachedMode) -> Element {
    let mut snap = use_signal(MonitorSnapshot::default);

    use_coroutine(move |_: UnboundedReceiver<()>| {
        let shared = shared.clone();
        async move {
            loop {
                tokio::time::sleep(Duration::from_millis(220)).await;
                if let Ok(guard) = shared.0.lock() {
                    snap.set(guard.clone());
                }
            }
        }
    });

    let cur = snap.read();
    let title = match mode {
        DetachedMode::Logs => "MENICILAIN // DETACHED CAUSAL LOGS VIEWER",
        DetachedMode::Comms => "MENICILAIN // DETACHED AI COMMS & WIRETAP",
        DetachedMode::Radar => "MENICILAIN // DETACHED TACTICAL GRID RADAR",
    };

    rsx! {
        style { dangerous_inner_html: "{STYLE_CSS}" }
        div { class: "detached-wrap",
            div { class: "top-bar",
                span { class: "lore-gold", "{title}" }
                span { class: "lore-green",
                    "TICK {cur.tick:04} | PWR: {cur.elec:.1}% ({cur.net_power:+.1}/t) | HULL: {cur.fac_pct:.1}% | GLUE: {cur.glue}"
                }
            }
            match mode {
                DetachedMode::Logs => rsx! {
                    div { class: "detached-panel",
                        div { class: "detached-list",
                            for (tag, body) in cur.logs.iter() {
                                div {
                                    span { class: "tag-log", "[{tag}] " }
                                    span { class: "log-body", "{body}" }
                                }
                            }
                        }
                    }
                },
                DetachedMode::Comms => rsx! {
                    div { class: "detached-panel",
                        div { class: "detached-list",
                            for (header, quote, is_hostile) in cur.comms.iter() {
                                div {
                                    span {
                                        class: if *is_hostile { "tag-msg-hostile" } else { "tag-msg-warn" },
                                        "{header} "
                                    }
                                    span {
                                        class: if *is_hostile { "quote-hostile" } else { "quote-warn" },
                                        "\"{quote}\""
                                    }
                                }
                            }
                        }
                    }
                },
                DetachedMode::Radar => rsx! {
                    div { class: "detached-panel",
                        div { class: "enlarge-radar-wrap",
                            div { class: "enlarge-radar-grid",
                                for tile in cur.radar.iter() {
                                    div {
                                        class: "{tile.classes}",
                                        title: "{tile.title}",
                                        "{tile.glyph}"
                                    }
                                }
                            }
                        }
                        div { class: "detached-list",
                            for line in cur.shrieker_lines.iter() {
                                div { class: "term-output", "{line}" }
                            }
                        }
                    }
                },
            }
        }
    }
}

fn spawn_detached_window(shared: SharedMonitor, mode: DetachedMode) {
    let (title, w, h) = match mode {
        DetachedMode::Logs => ("MENICILAIN // LOGS VIEWER", 760.0, 560.0),
        DetachedMode::Comms => ("MENICILAIN // COMMS & WIRETAP VIEWER", 760.0, 560.0),
        DetachedMode::Radar => ("MENICILAIN // SUB-LEVEL 04 RADAR", 680.0, 740.0),
    };
    let _ = window().new_window(
        VirtualDom::new_with_props(
            DetachedMonitorWindow,
            DetachedMonitorWindowProps { shared, mode },
        ),
        Config::new().with_window(
            WindowBuilder::new()
                .with_title(title)
                .with_inner_size(dioxus::desktop::LogicalSize::new(w, h)),
        ),
    );
}

fn scroll_feed_to_bottom() {
    let _ = document::eval(
        "let el = document.getElementById('log-stream'); if (el) { el.scrollTop = el.scrollHeight; }",
    );
}

fn scroll_briefing_to_bottom() {
    let _ = document::eval(
        "let el = document.querySelector('.type-stream'); if (el) { el.scrollTop = el.scrollHeight; }",
    );
}

fn sync_monitor_snapshot(
    environ: Signal<Environ>,
    wt_on: bool,
    entries: &[FeedEntry],
    radar_snap: &[RadarTileSnap],
    shared_monitor: &SharedMonitor,
) {
    let env_r = environ.read();
    let active_s = env_r.shriekers.iter().filter(|s| s.active).count();
    let online_g = env_r.count_online_generators();
    let net_pwr = (online_g as f64) * GENERATOR_OUTPUT_PER_TICK
        - (active_s as f64) * SHRIEKER_UPKEEP_PER_TICK;
    let (fac_hp, fac_max) = env_r.facility_integrity();
    let fac_pct = if fac_max > 0.0 {
        (fac_hp / fac_max) * 100.0
    } else {
        0.0
    };
    let shrieker_lines: Vec<String> = env_r
        .shriekers
        .iter()
        .map(|s| {
            let owner = env_r.describe_sector_owner(&s.pos);
            if s.active {
                format!(
                    "[ACTIVE] Shrieker #{} ({},{}) [Owner: {}] -> Shard in {}t | Drift in {}t",
                    s.uid,
                    s.pos.x,
                    s.pos.y,
                    owner,
                    s.turn_until_resonant_discordo,
                    s.turn_until_move
                )
            } else {
                format!(
                    "[SILENCED] Shrieker #{} ({},{}) [Owner: {}] -> Reboots in {}t",
                    s.uid,
                    s.pos.x,
                    s.pos.y,
                    owner,
                    s.close_turn.max(0)
                )
            }
        })
        .collect();

    if let Ok(mut guard) = shared_monitor.0.lock() {
        guard.tick = env_r.time;
        guard.elec = env_r.electricity_supply;
        guard.net_power = net_pwr;
        guard.fac_pct = fac_pct;
        guard.glue = env_r.player.glue;
        guard.silence_streak = env_r.quiet_shrieker_streak;
        guard.wiretap_on = wt_on;
        guard.shrieker_lines = shrieker_lines;
        if !radar_snap.is_empty() {
            guard.radar = radar_snap.to_vec();
        }
        guard.logs.clear();
        guard.comms.clear();
        for e in entries {
            match e {
                FeedEntry::LogLine { tag, body } => {
                    guard.logs.push((tag.clone(), body.clone()));
                }
                FeedEntry::MsgLine {
                    kind,
                    sender,
                    recipient,
                    info,
                    is_hostile,
                    is_wiretap,
                } => {
                    if *is_wiretap && !wt_on {
                        continue;
                    }
                    let prefix = if *is_wiretap { "TAP" } else { "MSG" };
                    let from = if *sender == OPERATOR_UID {
                        "OPERATOR".to_string()
                    } else {
                        uid_to_callsign(*sender)
                    };
                    let to = if *recipient == OPERATOR_UID {
                        "OPERATOR".to_string()
                    } else {
                        uid_to_callsign(*recipient)
                    };
                    guard.comms.push((
                        format!("[{prefix}::{kind}] {from} -> {to}:"),
                        info.clone(),
                        *is_hostile,
                    ));
                }
                _ => {}
            }
        }
    }
}

fn push_feed_entries(
    mut entries: VecDeque<FeedEntry>,
    mut feed: Signal<Vec<FeedEntry>>,
    mut output_active: Signal<bool>,
    environ: Signal<Environ>,
    wiretap_enabled: Signal<bool>,
    shared_monitor: Signal<SharedMonitor>,
) {
    if entries.is_empty() {
        return;
    }
    output_active.set(true);
    {
        let mut f = feed.write();
        f.extend(entries.drain(..));
        if f.len() > MAX_FEED_ENTRIES {
            let overflow = f.len() - MAX_FEED_ENTRIES;
            f.drain(0..overflow);
        }
        sync_monitor_snapshot(
            environ,
            *wiretap_enabled.read(),
            &f,
            &[],
            &shared_monitor.read(),
        );
    }
    scroll_feed_to_bottom();
    output_active.set(false);
}

fn get_radar_cell_style(
    is_main: bool,
    is_owned: bool,
    is_gen: bool,
    is_outage: bool,
    tot: f64,
    is_selected: bool,
    sensors_on: bool,
    has_shrieker: bool,
    anomaly_cnt: usize,
    blocked: bool,
) -> (&'static str, &'static str) {
    let class_str = match (
        is_main,
        is_owned,
        is_gen,
        is_outage,
        tot == 0.0,
        tot < 240.0,
        tot < 400.0,
        sensors_on && anomaly_cnt > 0,
        sensors_on && has_shrieker,
        is_selected,
    ) {
        (true, _, _, _, _, _, _, _, _, true) => "cell main-room selected",
        (true, _, _, _, _, _, _, _, _, false) => "cell main-room",
        (_, _, _, _, _, _, _, true, _, true) => "cell has-anomaly selected",
        (_, _, _, _, _, _, _, true, _, false) => "cell has-anomaly",
        (_, _, _, _, _, _, _, _, true, true) => "cell has-shrieker selected",
        (_, _, _, _, _, _, _, _, true, false) => "cell has-shrieker",
        (_, _, _, _, true, _, _, _, _, true) => "cell destroyed selected",
        (_, _, _, _, true, _, _, _, _, false) => "cell destroyed",
        (_, _, _, _, _, true, _, _, _, true) => "cell critical-dmg selected",
        (_, _, _, _, _, true, _, _, _, false) => "cell critical-dmg",
        (_, _, _, true, _, _, _, _, _, true) => "cell outage selected",
        (_, _, _, true, _, _, _, _, _, false) => "cell outage",
        (_, _, true, _, _, _, _, _, _, true) => "cell generator selected",
        (_, _, true, _, _, _, _, _, _, false) => "cell generator",
        (_, _, _, _, _, _, true, _, _, true) => "cell scuffed selected",
        (_, _, _, _, _, _, true, _, _, false) => "cell scuffed",
        (_, true, _, _, _, _, _, _, _, true) => "cell owned selected",
        (_, true, _, _, _, _, _, _, _, false) => "cell owned",
        (_, _, _, _, _, _, _, _, _, true) => "cell selected",
        _ => "cell",
    };

    let glyph = if is_main {
        "M"
    } else if sensors_on && anomaly_cnt > 0 {
        "!"
    } else if sensors_on && has_shrieker {
        "S"
    } else if is_gen {
        "G"
    } else if blocked {
        "X"
    } else if is_owned {
        "•"
    } else {
        ""
    };

    (class_str, glyph)
}

#[component]
pub fn App() -> Element {
    let mut show_briefing = use_signal(|| true);
    let mut lore_line_idx = use_signal(|| 0usize);
    let mut lore_char_idx = use_signal(|| 0usize);

    let mut environ = use_signal(Environ::new);
    let mut inbox = use_signal(Inbox::new);
    let mut outcome = use_signal(|| GameOutcome::Ongoing);

    let shared_monitor = use_signal(SharedMonitor::default);

    let mut focus_x = use_signal(|| MAIN_ROOM_X);
    let mut focus_y = use_signal(|| MAIN_ROOM_Y);
    let mut wiretap_enabled = use_signal(|| false);
    let mut show_sensors = use_signal(|| true);
    let mut show_facility_integrity = use_signal(|| true);
    let mut active_tab = use_signal(|| ActiveTab::Console);
    let mut enlarged_panel = use_signal(|| EnlargedPanel::None);

    let mut screen_glitch = use_signal(|| false);
    let mut storm_glitch = use_signal(|| false);
    let mut storm_flash_ticks = use_signal(|| 0u8);
    let mut output_active = use_signal(|| false);

    let mut cmd_input = use_signal(String::new);
    let mut cmd_history = use_signal(Vec::<String>::new);
    let mut history_cursor = use_signal(|| None::<usize>);

    let mut feed = use_signal(|| {
        let mut initial = Vec::with_capacity(64);
        initial.push(FeedEntry::SystemAlert(
            "CONTRACT UPLINK ESTABLISHED // KESTREL-OAKHAVEN SUB-LEVEL 04 [MENICILAIN ARRAY]"
                .to_string(),
        ));
        initial.push(FeedEntry::TermLine(
            "Type 'sitrep' for tactical priorities, 'check-ai' for AI territory ownership, or 'outlock' to advance tick."
                .to_string(),
        ));
        initial
    });

    let mut open_briefing = move || {
        lore_line_idx.set(0);
        lore_char_idx.set(0);
        show_briefing.set(true);
    };

    let mut finish_briefing_text = move || {
        lore_line_idx.set(BRIEFING_LINES.len());
        lore_char_idx.set(0);
        scroll_briefing_to_bottom();
    };

    use_coroutine(move |_: UnboundedReceiver<()>| async move {
        let mut ambient_acc_ms = 0u64;
        loop {
            tokio::time::sleep(Duration::from_millis(30)).await;

            if *show_briefing.read() {
                let l_idx = *lore_line_idx.read();
                if l_idx < BRIEFING_LINES.len() {
                    let c_idx = *lore_char_idx.read();
                    let line_len = BRIEFING_LINES[l_idx].text.chars().count();
                    let next_c = (c_idx + 2).min(line_len);
                    if next_c >= line_len {
                        lore_line_idx.set(l_idx + 1);
                        lore_char_idx.set(0);
                        scroll_briefing_to_bottom();
                    } else {
                        lore_char_idx.set(next_c);
                    }
                }
                continue;
            }

            let rem_flash = *storm_flash_ticks.read();
            if rem_flash > 0 {
                storm_flash_ticks.set(rem_flash - 1);
                if rem_flash == 1 {
                    storm_glitch.set(false);
                }
            }

            if *outcome.read() != GameOutcome::Ongoing {
                continue;
            }

            ambient_acc_ms += 30;
            if ambient_acc_ms >= 7500 {
                ambient_acc_ms = 0;
                if fastrand::f64() < 0.06 {
                    screen_glitch.set(true);
                    tokio::time::sleep(Duration::from_millis(280)).await;
                    screen_glitch.set(false);
                }
            }
        }
    });

    let mut drain_storm_alerts = move |batch: &mut VecDeque<FeedEntry>| {
        let alerts: Vec<String> = {
            let mut env_w = environ.write();
            std::mem::take(&mut env_w.pending_storm_alerts)
        };
        if !alerts.is_empty() {
            storm_glitch.set(true);
            storm_flash_ticks.set(18);
            for alert in alerts {
                batch.push_back(FeedEntry::CyberStormAlert(alert));
            }
        }
    };

    let mut advance_round = move || {
        if *outcome.read() != GameOutcome::Ongoing {
            return;
        }

        if *output_active.read() {
            let mut hold = VecDeque::with_capacity(1);
            hold.push_back(FeedEntry::SystemAlert(
                "HOLD // PREVIOUS TICK OUTPUT STILL DISPLAYING.".to_string(),
            ));
            push_feed_entries(
                hold,
                feed,
                output_active,
                environ,
                wiretap_enabled,
                shared_monitor,
            );
            return;
        }

        let prev_log_len = environ.read().logger.log_history.len();
        let prev_wiretap_len = inbox.read().wiretap_history.len();

        let next_outcome = environ.write().step_round(&mut inbox.write());
        outcome.set(next_outcome);

        let mut batch = VecDeque::with_capacity(28);
        let env_read = environ.read();
        let new_logs = &env_read.logger.log_history[prev_log_len..];
        let mut door_ops = 0;
        let mut power_ops = 0;
        let mut shrieker_ops = 0;
        let mut repair_ops = 0;
        let mut shard_hits = 0;
        let mut subsumptions = 0;
        for log in new_logs {
            match log.action {
                LogAction::OpenDoor(_) | LogAction::CloseDoor(_) | LogAction::DoorAutoClose(_) => {
                    door_ops += 1
                }
                LogAction::ToggleBlockade => power_ops += 1,
                LogAction::EnableShrieker
                | LogAction::DisableShrieker
                | LogAction::ShriekerReboot { .. } => shrieker_ops += 1,
                LogAction::GlueRepair { .. } => repair_ops += 1,
                LogAction::ResonanceShard { .. } => shard_hits += 1,
                LogAction::AiSubsumed { .. } => subsumptions += 1,
                _ => {}
            }
        }

        let mut damaged_sectors = 0;
        for row in &env_read.floor.sectors {
            for sec in row {
                if sec.get_total_integrity() < 400.0 {
                    damaged_sectors += 1;
                }
            }
        }

        let (fac_hp, fac_max) = env_read.facility_integrity();
        let fac_pct = if fac_max > 0.0 {
            (fac_hp / fac_max) * 100.0
        } else {
            0.0
        };
        let active_s = env_read.shriekers.iter().filter(|s| s.active).count();
        let online_g = env_read.count_online_generators();
        let net_power = (online_g as f64) * GENERATOR_OUTPUT_PER_TICK
            - (active_s as f64) * SHRIEKER_UPKEEP_PER_TICK;

        let new_msgs_count = inbox.read().wiretap_history.len() - prev_wiretap_len;
        let round_num = env_read.time;

        for log in new_logs {
            batch.push_back(FeedEntry::LogLine {
                tag: log.action.short_tag().to_string(),
                body: log
                    .action
                    .describe_causal(log.actor_uid, log.sector_uid, log.pos.clone()),
            });
        }

        // Build a concise human-readable headline for the tick
        let soonest_shard = env_read
            .shriekers
            .iter()
            .filter(|s| s.active)
            .min_by_key(|s| s.turn_until_resonant_discordo)
            .map(|s| {
                format!(
                    "Next Shard: ({},{}) in {}t",
                    s.pos.x, s.pos.y, s.turn_until_resonant_discordo
                )
            })
            .unwrap_or_else(|| "All Shriekers silent".to_string());

        let headline = if subsumptions > 0 {
            format!(
                "AI SUBSUMPTION OCCURRED ({}) | {} | Power {:+.1}/t",
                subsumptions, soonest_shard, net_power
            )
        } else if shard_hits > 0 {
            format!(
                "RESONANCE SHARD DETONATED ({}x) | {} | Power {:+.1}/t",
                shard_hits, soonest_shard, net_power
            )
        } else {
            format!("{} | Power {:+.1}/t", soonest_shard, net_power)
        };

        let main_room = &env_read.floor.sectors[MAIN_ROOM_Y as usize][MAIN_ROOM_X as usize];
        if main_room.get_total_integrity() < 320.0 {
            batch.push_back(FeedEntry::SystemAlert(format!(
                "WARNING // PERIMETER BREACH AT MAIN_ROOM (8,8) — INTEGRITY {:.1}/400.0",
                main_room.get_total_integrity()
            )));
        }
        drop(env_read);

        drain_storm_alerts(&mut batch);

        let inbox_read = inbox.read();
        for (recipient_uid, m) in &inbox_read.wiretap_history[prev_wiretap_len..] {
            let is_wiretap = m.sender_uid != OPERATOR_UID && *recipient_uid != OPERATOR_UID;
            let kind_str = format!("{:?}", m.kind)
                .split(['(', '{', ' '])
                .next()
                .unwrap_or("MSG")
                .to_string();
            let is_hostile = matches!(
                m.kind,
                crate::MessageKind::MessageKind::Contempt
                    | crate::MessageKind::MessageKind::Ultimatum { .. }
            );
            batch.push_back(FeedEntry::MsgLine {
                kind: kind_str,
                sender: m.sender_uid,
                recipient: *recipient_uid,
                info: m.info.clone(),
                is_hostile,
                is_wiretap,
            });
        }
        drop(inbox_read);

        batch.push_back(FeedEntry::TickDigest {
            tick: round_num,
            fac_pct,
            net_power,
            doors: door_ops,
            power: power_ops,
            shriekers: shrieker_ops,
            repairs: repair_ops,
            messages: new_msgs_count,
            damaged_sectors,
            headline,
        });

        push_feed_entries(
            batch,
            feed,
            output_active,
            environ,
            wiretap_enabled,
            shared_monitor,
        );
    };

    if *show_briefing.read() {
        let cur_line = *lore_line_idx.read();
        let cur_chars = *lore_char_idx.read();
        let typing_done = cur_line >= BRIEFING_LINES.len();

        return rsx! {
            style { dangerous_inner_html: "{STYLE_CSS}" }
            div {
                class: "briefing-screen",
                tabindex: "0",
                autofocus: true,
                onkeydown: move |evt| {
                    if evt.key() == Key::Enter {
                        if !typing_done {
                            finish_briefing_text();
                        } else {
                            show_briefing.set(false);
                        }
                    }
                },
                div { class: "briefing-box",
                    div { class: "briefing-header",
                        span { class: "lore-red", "TTY-04 // MENICILAIN RECOVERY UPLINK" }
                        span { class: "lore-gold", "RETRO LINE-PRINT BRIEFING" }
                    }

                    div { class: "type-stream",
                        for (idx, item) in BRIEFING_LINES.iter().enumerate() {
                            if idx < cur_line {
                                div {
                                    class: match item.tone {
                                        LoreTone::Red => "lore-red",
                                        LoreTone::Gold => "lore-gold",
                                        LoreTone::Green => "lore-green",
                                    },
                                    "{item.text}"
                                }
                            } else if idx == cur_line {
                                {
                                    let partial: String = item.text.chars().take(cur_chars).collect();
                                    rsx! {
                                        div {
                                            class: match item.tone {
                                                LoreTone::Red => "lore-red",
                                                LoreTone::Gold => "lore-gold",
                                                LoreTone::Green => "lore-green",
                                            },
                                            "{partial}"
                                            span { class: "type-cursor" }
                                        }
                                    }
                                }
                            }
                        }
                    }

                    div { class: "briefing-footer",
                        span { class: "lore-green",
                            if typing_done {
                                "TRANSMISSION COMPLETE // READY FOR BREACH CONTROL"
                            } else {
                                "PRINTING LINES..."
                            }
                        }
                        div { class: "briefing-actions",
                            if !typing_done {
                                button {
                                    class: "skip-btn",
                                    onclick: move |_| finish_briefing_text(),
                                    "[ PRINT ALL ]"
                                }
                            }
                            button {
                                class: "launch-btn",
                                onclick: move |_| show_briefing.set(false),
                                "[ ENTER TERMINAL ]"
                            }
                        }
                    }
                }
            }
        };
    }

    let busy_displaying = *output_active.read();

    let env = environ.read();
    let tick = env.time;
    let elec = env.electricity_supply.clamp(0.0, 100.0);
    let online_gens = env.count_online_generators();
    let active_shriekers = env.shriekers.iter().filter(|s| s.active).count();
    let net_power = (online_gens as f64) * GENERATOR_OUTPUT_PER_TICK
        - (active_shriekers as f64) * SHRIEKER_UPKEEP_PER_TICK;
    let operator_glue = env.player.glue;
    let glue_income = ((env.player.accessor.access_cards.len() as u32) / 2).max(1);

    let elec_status = if elec > 25.0 {
        "[ONLINE]"
    } else if elec > 0.0 {
        "[BROWNOUT]"
    } else {
        "[BLACKOUT]"
    };

    let fx = *focus_x.read();
    let fy = *focus_y.read();
    let focus_pos = Position { x: fx, y: fy };
    let focus_owner = env.describe_sector_owner(&focus_pos);
    let sector = &env.floor.sectors[fy as usize][fx as usize];
    let sec_integrity = sector.get_total_integrity();
    let sec_pct = (sec_integrity / 400.0) * 100.0;

    let (fac_hp, fac_max) = env.facility_integrity();
    let fac_pct = if fac_max > 0.0 {
        (fac_hp / fac_max) * 100.0
    } else {
        0.0
    };
    let use_fac_bar = *show_facility_integrity.read();
    let integrity_bar_pct = if use_fac_bar { fac_pct } else { sec_pct };

    let silent_streak = env.quiet_shrieker_streak;
    let living_ais = env.ai.iter().filter(|a| a.alive).count();
    let total_anomalies = env.floor.anomalies.len();
    let current_outcome = *outcome.read();
    let wiretap_on = *wiretap_enabled.read();
    let sensors_on = *show_sensors.read();
    let cur_tab = *active_tab.read();
    let cur_enlarged = *enlarged_panel.read();

    let main_room_integrity =
        env.floor.sectors[MAIN_ROOM_Y as usize][MAIN_ROOM_X as usize].get_total_integrity();
    let is_critical = elec < 30.0 || main_room_integrity < 250.0;

    let mut radar_cells = Vec::with_capacity((WIDTH * HEIGHT) as usize);
    let mut radar_snaps = Vec::with_capacity((WIDTH * HEIGHT) as usize);
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let pos = Position { x, y };
            let sec = &env.floor.sectors[y as usize][x as usize];
            let card = get_access_card_from_pos(&pos);
            let is_owned = env.player.accessor.has_access(&card);
            let is_main = x == MAIN_ROOM_X && y == MAIN_ROOM_Y;
            let is_gen = sec.kind == Type::GENERATOR;
            let is_outage = env.floor.is_blocked_child(sec);
            let tot = sec.get_total_integrity();
            let is_selected = x == fx && y == fy;

            let shrieker_opt = env.shriekers.iter().find(|s| s.pos == pos);
            let has_active_shrieker = shrieker_opt.map(|s| s.active).unwrap_or(false);
            let anomaly_cnt = env.floor.anomalies.iter().filter(|a| a.pos == pos).count();

            let (classes, glyph) = get_radar_cell_style(
                is_main,
                is_owned,
                is_gen,
                is_outage,
                tot,
                is_selected,
                sensors_on,
                has_active_shrieker,
                anomaly_cnt,
                sec.blocked,
            );

            let owner = env.describe_sector_owner(&pos);
            let shrieker_info = match shrieker_opt {
                Some(s) if s.active => {
                    format!("ACTIVE (Shard in {}t)", s.turn_until_resonant_discordo)
                }
                Some(s) => format!("SILENCED (Reboots in {}t)", s.close_turn.max(0)),
                None => "None".to_string(),
            };
            let title = format!(
                "Sector ({},{}) | Owner: {} | HP: {:.0}/400 | Shrieker: {} | Anomalies: {}",
                x, y, owner, tot, shrieker_info, anomaly_cnt
            );

            radar_cells.push((x, y, classes, glyph, title.clone()));
            radar_snaps.push(RadarTileSnap {
                x,
                y,
                classes,
                glyph,
                title,
            });
        }
    }

    let ai_roster: Vec<(u64, String, String, u32, bool, String)> = env
        .ai
        .iter()
        .map(|a| {
            let coords: Vec<String> = a
                .accessor
                .access_cards
                .iter()
                .map(|c| {
                    let p = get_pos_from_access_card(c);
                    format!("({},{})", p.x, p.y)
                })
                .collect();
            (
                a.uid,
                uid_to_callsign(a.uid),
                format!("{:?}", uid_to_archetype(a.uid)),
                a.glue,
                a.alive,
                coords.join(", "),
            )
        })
        .collect();
    drop(env);

    sync_monitor_snapshot(
        environ,
        wiretap_on,
        &feed.read(),
        &radar_snaps,
        &shared_monitor.read(),
    );

    let wrapper_class = if *storm_glitch.read() {
        "crt-wrapper storm-glitch"
    } else if *screen_glitch.read() {
        "crt-wrapper screen-glitch"
    } else {
        "crt-wrapper"
    };

    rsx! {
        style { dangerous_inner_html: "{STYLE_CSS}" }
        div {
            class: "{wrapper_class}",
            onkeydown: move |evt| {
                if evt.key() == Key::Escape && *enlarged_panel.read() != EnlargedPanel::None {
                    enlarged_panel.set(EnlargedPanel::None);
                }
            },

            if cur_enlarged != EnlargedPanel::None {
                div { class: "enlarge-modal",
                    div { class: "pane-subbar",
                        span { class: "lore-gold",
                            match cur_enlarged {
                                EnlargedPanel::Radar => "ENLARGED TACTICAL GRID [16x16] — HOVER FOR OWNER & HP",
                                EnlargedPanel::Telemetry => "ENLARGED AI CALLSIGN & TERRITORY OWNERSHIP ROSTER",
                                EnlargedPanel::Console => "ENLARGED STREAM VIEW",
                                EnlargedPanel::None => "",
                            }
                        }
                        div { class: "subbar-right",
                            if cur_enlarged == EnlargedPanel::Radar {
                                button {
                                    class: "wiretap-btn",
                                    onclick: move |_| {
                                        spawn_detached_window(
                                            shared_monitor.read().clone(),
                                            DetachedMode::Radar,
                                        );
                                    },
                                    "DETACH TO OS WINDOW"
                                }
                            }
                            button {
                                class: "wiretap-btn active",
                                onclick: move |_| enlarged_panel.set(EnlargedPanel::None),
                                "[ CLOSE ENLARGED VIEW (ESC) ]"
                            }
                        }
                    }

                    if cur_enlarged == EnlargedPanel::Radar {
                        div { class: "enlarge-radar-wrap",
                            div { class: "enlarge-radar-grid",
                                for (cx, cy, classes, glyph, title) in radar_cells.iter() {
                                    {
                                        let cx = *cx;
                                        let cy = *cy;
                                        rsx! {
                                            button {
                                                class: "{classes}",
                                                title: "{title}",
                                                onclick: move |_| {
                                                    focus_x.set(cx);
                                                    focus_y.set(cy);
                                                    let prev_len = environ.read().player.terminal.messageHistory.len();
                                                    environ.write().execute_player_command(
                                                        format!("check-sector {} {}", cx, cy),
                                                        &mut inbox.write(),
                                                    );
                                                    let mut batch = VecDeque::with_capacity(4);
                                                    let env_r = environ.read();
                                                    for line in &env_r.player.terminal.messageHistory[prev_len..] {
                                                        batch.push_back(FeedEntry::TermLine(line.clone()));
                                                    }
                                                    drop(env_r);
                                                    push_feed_entries(
                                                        batch,
                                                        feed,
                                                        output_active,
                                                        environ,
                                                        wiretap_enabled,
                                                        shared_monitor,
                                                    );
                                                },
                                                "{glyph}"
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    } else if cur_enlarged == EnlargedPanel::Telemetry {
                        div { class: "stream-box",
                            for (uid, callsign, arch, glue, alive, sectors_str) in ai_roster.iter() {
                                div { class: "digest-end-card",
                                    div { class: "digest-top",
                                        span {
                                            class: if *alive { "d-green" } else { "d-red" },
                                            "{callsign} [UID {uid}] — {arch}"
                                        }
                                        span { class: "d-amber",
                                            if *alive { "ALIVE | GLUE: {glue}" } else { "ELIMINATED / SUBSUMED" }
                                        }
                                    }
                                    div { class: "term-output",
                                        "Controlled Sectors: {sectors_str}"
                                    }
                                }
                            }
                        }
                    } else if cur_enlarged == EnlargedPanel::Console {
                        div { class: "stream-box",
                            for entry in feed.read().iter() {
                                match entry {
                                    FeedEntry::OperatorCmd(cmd) => rsx! { div { class: "op-cmd-line", "{cmd}" } },
                                    FeedEntry::LogLine { tag, body } => rsx! {
                                        div {
                                            span { class: "tag-log", "[{tag}] " }
                                            span { class: "log-body", "{body}" }
                                        }
                                    },
                                    FeedEntry::MsgLine { kind, sender, recipient, info, is_hostile, is_wiretap } => {
                                        if *is_wiretap && !wiretap_on {
                                            rsx! {}
                                        } else {
                                            let from_label = if *sender == OPERATOR_UID { "OPERATOR".to_string() } else { uid_to_callsign(*sender) };
                                            let to_label = if *recipient == OPERATOR_UID { "OPERATOR".to_string() } else { uid_to_callsign(*recipient) };
                                            rsx! {
                                                div {
                                                    span { class: if *is_hostile { "tag-msg-hostile" } else { "tag-msg-warn" }, "[{kind}] " }
                                                    span { "{from_label} -> {to_label}: " }
                                                    span { class: if *is_hostile { "quote-hostile" } else { "quote-warn" }, "\"{info}\"" }
                                                }
                                            }
                                        }
                                    }
                                    FeedEntry::SystemAlert(a) => rsx! { div { class: "sys-alert", "{a}" } },
                                    FeedEntry::CyberStormAlert(a) => rsx! { div { class: "storm-alert", "{a}" } },
                                    FeedEntry::TermLine(t) => rsx! { div { class: "term-output", "{t}" } },
                                    FeedEntry::TickDigest { tick, fac_pct, net_power, doors, power, shriekers, repairs, messages, damaged_sectors, headline } => rsx! {
                                        div { class: "digest-end-card",
                                            div { class: "digest-top",
                                                span { class: "digest-heading", "TICK {tick:04} // HULL {fac_pct:.1}% | PWR {net_power:+.1}/t" }
                                                span { "Doors:{doors} | Pwr:{power} | Shriekers:{shriekers} | Repairs:{repairs} | Comms:{messages} | Dmg:{damaged_sectors}" }
                                            }
                                            div { class: "digest-headline", "{headline}" }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            div { class: "top-bar",
                div { class: "top-left",
                    div { class: "rec-badge",
                        span { class: "rec-dot" }
                        span { "UPLINK // LIVE" }
                    }
                    span {
                        class: if is_critical { "header-title glitch-active" } else { "header-title" },
                        "SECTOR [{fx:02},{fy:02}] // {focus_owner}"
                    }
                }
                div { class: "top-right",
                    span { class: "glue-pill",
                        "GLUE: {operator_glue} (+{glue_income}/t)"
                    }
                    span {
                        class: if busy_displaying { "turn-badge busy" } else { "turn-badge ready" },
                        if busy_displaying {
                            "DISPLAYING OUTPUT"
                        } else {
                            "OPERATOR TURN"
                        }
                    }
                    span { class: "tick-counter",
                        "TICK {tick:04} / 7000"
                    }
                }
            }

            div { class: "workspace",
                div {
                    class: if is_critical { "terminal-pane critical" } else { "terminal-pane" },
                    div { class: "pane-subbar",
                        div { class: "filter-group",
                            span { "VIEW:" }
                            button {
                                class: if cur_tab == ActiveTab::Console { "filter-pill active" } else { "filter-pill" },
                                onclick: move |_| {
                                    active_tab.set(ActiveTab::Console);
                                    scroll_feed_to_bottom();
                                },
                                "CONSOLE"
                            }
                            button {
                                class: if cur_tab == ActiveTab::Logs { "filter-pill active" } else { "filter-pill" },
                                onclick: move |_| {
                                    active_tab.set(ActiveTab::Logs);
                                    scroll_feed_to_bottom();
                                },
                                "LOGS VIEWER"
                            }
                            button {
                                class: if cur_tab == ActiveTab::Comms { "filter-pill active" } else { "filter-pill" },
                                onclick: move |_| {
                                    active_tab.set(ActiveTab::Comms);
                                    scroll_feed_to_bottom();
                                },
                                "COMMS VIEWER"
                            }
                        }
                        div { class: "subbar-right",
                            button {
                                class: "wiretap-btn",
                                onclick: move |_| enlarged_panel.set(EnlargedPanel::Console),
                                "ENLARGE"
                            }
                            button {
                                class: "wiretap-btn",
                                onclick: move |_| {
                                    spawn_detached_window(
                                        shared_monitor.read().clone(),
                                        DetachedMode::Logs,
                                    );
                                },
                                "DETACH LOGS"
                            }
                            button {
                                class: "wiretap-btn",
                                onclick: move |_| {
                                    spawn_detached_window(
                                        shared_monitor.read().clone(),
                                        DetachedMode::Comms,
                                    );
                                },
                                "DETACH COMMS"
                            }
                            button {
                                class: "wiretap-btn",
                                onclick: move |_| open_briefing(),
                                "BRIEFING"
                            }
                            button {
                                class: if wiretap_on { "wiretap-btn active" } else { "wiretap-btn" },
                                onclick: move |_| {
                                    let next = !*wiretap_enabled.read();
                                    wiretap_enabled.set(next);
                                    let mut batch = VecDeque::with_capacity(1);
                                    batch.push_back(FeedEntry::SystemAlert(if next {
                                        "SUB-CARRIER WIRETAP ENGAGED // INTERCEPTING ALL AI-TO-AI TRANSMISSIONS".to_string()
                                    } else {
                                        "SUB-CARRIER WIRETAP DISENGAGED // RESTRICTED TO DIRECT OPERATOR COMMS".to_string()
                                    }));
                                    push_feed_entries(
                                        batch,
                                        feed,
                                        output_active,
                                        environ,
                                        wiretap_enabled,
                                        shared_monitor,
                                    );
                                },
                                if wiretap_on {
                                    "WIRETAP: [ON]"
                                } else {
                                    "WIRETAP: [OFF]"
                                }
                            }
                        }
                    }

                    div { id: "log-stream", class: "stream-box",
                        for entry in feed.read().iter() {
                            {
                                let visible_under_tab = match (entry, cur_tab) {
                                    (FeedEntry::LogLine { .. }, ActiveTab::Logs) => true,
                                    (_, ActiveTab::Logs) => false,
                                    (FeedEntry::MsgLine { .. }, ActiveTab::Comms) => true,
                                    (_, ActiveTab::Comms) => false,
                                    (FeedEntry::LogLine { .. } | FeedEntry::MsgLine { .. }, ActiveTab::Console) => false,
                                    (_, ActiveTab::Console) => true,
                                };

                                if !visible_under_tab {
                                    rsx! {}
                                } else {
                                    match entry {
                                        FeedEntry::OperatorCmd(cmd) => rsx! {
                                            div { class: "op-cmd-line", "{cmd}" }
                                        },
                                        FeedEntry::LogLine { tag, body } => rsx! {
                                            div {
                                                span { class: "tag-log", "[{tag}] " }
                                                span { class: "log-body", "{body}" }
                                            }
                                        },
                                        FeedEntry::MsgLine { kind, sender, recipient, info, is_hostile, is_wiretap } => {
                                            if *is_wiretap && !wiretap_on {
                                                rsx! {}
                                            } else {
                                                let from_label = if *sender == OPERATOR_UID {
                                                    "OPERATOR".to_string()
                                                } else {
                                                    uid_to_callsign(*sender)
                                                };
                                                let to_label = if *recipient == OPERATOR_UID {
                                                    "OPERATOR".to_string()
                                                } else {
                                                    uid_to_callsign(*recipient)
                                                };
                                                rsx! {
                                                    div {
                                                        span {
                                                            class: if *is_hostile { "tag-msg-hostile glitch-active" } else { "tag-msg-warn" },
                                                            if *is_wiretap {
                                                                "[TAP::{kind}] "
                                                            } else {
                                                                "[MSG::{kind}] "
                                                            }
                                                        }
                                                        span { "{from_label} -> {to_label}: " }
                                                        span {
                                                            class: if *is_hostile { "quote-hostile" } else { "quote-warn" },
                                                            "\"{info}\""
                                                        }
                                                    }
                                                }
                                            }
                                        },
                                        FeedEntry::SystemAlert(alert) => rsx! {
                                            div { class: "sys-alert glitch-active", "{alert}" }
                                        },
                                        FeedEntry::CyberStormAlert(alert) => rsx! {
                                            div { class: "storm-alert glitch-active", "{alert}" }
                                        },
                                        FeedEntry::TermLine(text) => rsx! {
                                            div { class: "term-output", "{text}" }
                                        },
                                        FeedEntry::TickDigest { tick, fac_pct, net_power, doors, power, shriekers, repairs, messages, damaged_sectors, headline } => rsx! {
                                            div { class: "digest-end-card",
                                                div { class: "digest-top",
                                                    span { class: "digest-heading", "TICK {tick:04} // FACILITY HULL: {fac_pct:.1}% | PWR: {net_power:+.1}/t" }
                                                    div { class: "digest-summary",
                                                        span { class: "d-green", "Doors: {doors}" }
                                                        span { class: "d-amber", "Power: {power}" }
                                                        span { class: "d-amber", "Shriekers: {shriekers}" }
                                                        span { class: "d-green", "Repairs: {repairs}" }
                                                        span { class: "d-green", "Comms: {messages}" }
                                                        span { class: "d-red", "Damaged: {damaged_sectors}" }
                                                    }
                                                }
                                                div { class: "digest-headline", "{headline}" }
                                            }
                                        },
                                    }
                                }
                            }
                        }
                    }

                    div { class: "prompt-row",
                        span { class: "prompt-prefix",
                            if busy_displaying {
                                "breaker@menicilain [WAIT]:~$"
                            } else {
                                "breaker@menicilain:~$"
                            }
                        }
                        input {
                            class: "prompt-input",
                            r#type: "text",
                            autofocus: true,
                            placeholder: "sitrep | check-ai | repair <x> <y> | disable-shrieker <x> <y> | outlock",
                            value: "{cmd_input}",
                            oninput: move |evt| cmd_input.set(evt.value()),
                            onkeydown: move |evt| {
                                match evt.key() {
                                    Key::ArrowUp => {
                                        let hist = cmd_history.read();
                                        if hist.is_empty() {
                                            return;
                                        }
                                        let next_idx = match *history_cursor.read() {
                                            None => hist.len() - 1,
                                            Some(0) => 0,
                                            Some(idx) => idx - 1,
                                        };
                                        history_cursor.set(Some(next_idx));
                                        cmd_input.set(hist[next_idx].clone());
                                    }
                                    Key::ArrowDown => {
                                        let hist = cmd_history.read();
                                        let cur = *history_cursor.read();
                                        if let Some(idx) = cur {
                                            if idx + 1 < hist.len() {
                                                history_cursor.set(Some(idx + 1));
                                                cmd_input.set(hist[idx + 1].clone());
                                            } else {
                                                history_cursor.set(None);
                                                cmd_input.set(String::new());
                                            }
                                        }
                                    }
                                    Key::Enter => {
                                        let raw = cmd_input.read().trim().to_string();
                                        cmd_input.set(String::new());
                                        history_cursor.set(None);
                                        if raw.is_empty() {
                                            return;
                                        }

                                        cmd_history.write().push(raw.clone());

                                        if raw.eq_ignore_ascii_case("outlock") {
                                            if busy_displaying {
                                                let mut hold = VecDeque::with_capacity(1);
                                                hold.push_back(FeedEntry::SystemAlert(
                                                    "HOLD // STILL DISPLAYING PREVIOUS TICK INFO.".to_string(),
                                                ));
                                                push_feed_entries(
                                                    hold,
                                                    feed,
                                                    output_active,
                                                    environ,
                                                    wiretap_enabled,
                                                    shared_monitor,
                                                );
                                                return;
                                            }
                                            let mut cmd_line = VecDeque::with_capacity(1);
                                            cmd_line.push_back(FeedEntry::OperatorCmd(
                                                format!("breaker@menicilain:~$ {}", raw),
                                            ));
                                            push_feed_entries(
                                                cmd_line,
                                                feed,
                                                output_active,
                                                environ,
                                                wiretap_enabled,
                                                shared_monitor,
                                            );
                                            advance_round();
                                        } else if raw.eq_ignore_ascii_case("clear") {
                                            feed.write().clear();
                                            sync_monitor_snapshot(
                                                environ,
                                                *wiretap_enabled.read(),
                                                &[],
                                                &[],
                                                &shared_monitor.read(),
                                            );
                                        } else if raw.eq_ignore_ascii_case("briefing") || raw.eq_ignore_ascii_case("lore") {
                                            open_briefing();
                                        } else {
                                            let mut batch = VecDeque::with_capacity(8);
                                            batch.push_back(FeedEntry::OperatorCmd(
                                                format!("breaker@menicilain:~$ {}", raw),
                                            ));

                                            if raw.eq_ignore_ascii_case("wiretap") {
                                                let next = !*wiretap_enabled.read();
                                                wiretap_enabled.set(next);
                                                batch.push_back(FeedEntry::SystemAlert(if next {
                                                    "SUB-CARRIER WIRETAP ENGAGED // INTERCEPTING ALL AI-TO-AI TRANSMISSIONS".to_string()
                                                } else {
                                                    "SUB-CARRIER WIRETAP DISENGAGED // RESTRICTED TO DIRECT OPERATOR COMMS".to_string()
                                                }));
                                            } else if raw.eq_ignore_ascii_case("wiretap on") {
                                                wiretap_enabled.set(true);
                                                batch.push_back(FeedEntry::SystemAlert(
                                                    "SUB-CARRIER WIRETAP ENGAGED // INTERCEPTING ALL AI-TO-AI TRANSMISSIONS".to_string(),
                                                ));
                                            } else if raw.eq_ignore_ascii_case("wiretap off") {
                                                wiretap_enabled.set(false);
                                                batch.push_back(FeedEntry::SystemAlert(
                                                    "SUB-CARRIER WIRETAP DISENGAGED // RESTRICTED TO DIRECT OPERATOR COMMS".to_string(),
                                                ));
                                            } else {
                                                let parts: Vec<&str> = raw.split_whitespace().collect();
                                                if parts.first().map(|s| s.eq_ignore_ascii_case("check-sector")).unwrap_or(false) {
                                                    if let (Some(Ok(x)), Some(Ok(y))) = (
                                                        parts.get(1).map(|s| s.parse::<u16>()),
                                                        parts.get(2).map(|s| s.parse::<u16>()),
                                                    ) {
                                                        if x < WIDTH && y < HEIGHT {
                                                            focus_x.set(x);
                                                            focus_y.set(y);
                                                        }
                                                    }
                                                }

                                                let prev_len = environ.read().player.terminal.messageHistory.len();
                                                let prev_wiretap_len = inbox.read().wiretap_history.len();

                                                environ.write().execute_player_command(raw, &mut inbox.write());

                                                let env_r = environ.read();
                                                for line in &env_r.player.terminal.messageHistory[prev_len..] {
                                                    batch.push_back(FeedEntry::TermLine(line.clone()));
                                                }
                                                drop(env_r);

                                                drain_storm_alerts(&mut batch);

                                                let inbox_r = inbox.read();
                                                for (recipient_uid, m) in &inbox_r.wiretap_history[prev_wiretap_len..] {
                                                    let kind_str = format!("{:?}", m.kind)
                                                        .split(['(', '{', ' '])
                                                        .next()
                                                        .unwrap_or("MSG")
                                                        .to_string();
                                                    batch.push_back(FeedEntry::MsgLine {
                                                        kind: kind_str,
                                                        sender: m.sender_uid,
                                                        recipient: *recipient_uid,
                                                        info: m.info.clone(),
                                                        is_hostile: false,
                                                        is_wiretap: false,
                                                    });
                                                }
                                            }

                                            push_feed_entries(
                                                batch,
                                                feed,
                                                output_active,
                                                environ,
                                                wiretap_enabled,
                                                shared_monitor,
                                            );
                                        }
                                    }
                                    _ => {}
                                }
                            }
                        }
                    }
                }

                div { class: "side-pane",
                    div { class: "metric-block",
                        div { class: "metric-header",
                            span { class: "metric-label", "POWER ({net_power:+.1}/t):" }
                            span {
                                class: if elec > 25.0 { "metric-val-green" } else { "metric-val-red glitch-active" },
                                "{elec:.1}% {elec_status}"
                            }
                        }
                        div { class: "bar-track",
                            div {
                                class: "bar-fill-elec",
                                style: "width: {elec:.1}%;"
                            }
                        }
                    }

                    div { class: "metric-block",
                        div { class: "metric-header",
                            if use_fac_bar {
                                span { class: "metric-label", "FACILITY HULL:" }
                                span {
                                    class: if fac_pct > 45.0 { "metric-val-amber" } else { "metric-val-red glitch-active" },
                                    "{fac_hp:.0}/{fac_max:.0} [{fac_pct:.1}%]"
                                }
                            } else {
                                span { class: "metric-label", "SEC [{fx:02},{fy:02}]:" }
                                span {
                                    class: if sec_pct > 35.0 { "metric-val-amber" } else { "metric-val-red glitch-active" },
                                    "{sec_integrity:.1}/400 [{sec_pct:.1}%]"
                                }
                            }
                            button {
                                class: "wiretap-btn",
                                onclick: move |_| show_facility_integrity.toggle(),
                                if use_fac_bar { "FACILITY" } else { "SECTOR" }
                            }
                        }
                        div { class: "bar-track",
                            div {
                                class: "bar-fill-integrity",
                                style: "width: {integrity_bar_pct:.1}%;"
                            }
                        }
                    }

                    div { class: "objectives-box",
                        div { class: "obj-card",
                            div { class: "obj-title", "SILENCE LOCK" }
                            div { class: "obj-value", "{silent_streak} / 500" }
                        }
                        div { class: "obj-card",
                            div { class: "obj-title", "ROGUE AIs / GENS" }
                            div { class: "obj-value", "{living_ais} / {online_gens}" }
                        }
                        div { class: "obj-card",
                            div { class: "obj-title", "SHRIEKERS / ANOM" }
                            div { class: "obj-value", "{active_shriekers} / {total_anomalies}" }
                        }
                        div { class: "obj-card",
                            div { class: "obj-title", "AIRLOCK CORE (8,8)" }
                            div { class: "obj-value", "{main_room_integrity:.0} / 400" }
                        }
                    }

                    div { class: "radar-box",
                        div { class: "radar-header",
                            span { "SUB-LEVEL 04 [16x16]" }
                            div { class: "radar-tools",
                                button {
                                    class: "wiretap-btn",
                                    onclick: move |_| enlarged_panel.set(EnlargedPanel::Radar),
                                    "ENLARGE"
                                }
                                button {
                                    class: "wiretap-btn",
                                    onclick: move |_| {
                                        spawn_detached_window(
                                            shared_monitor.read().clone(),
                                            DetachedMode::Radar,
                                        );
                                    },
                                    "POP OUT"
                                }
                            }
                        }
                        div { class: "radar-grid",
                            for (cx, cy, classes, glyph, title) in radar_cells {
                                button {
                                    class: "{classes}",
                                    title: "{title}",
                                    onclick: move |_| {
                                        focus_x.set(cx);
                                        focus_y.set(cy);
                                        let prev_len = environ.read().player.terminal.messageHistory.len();
                                        environ.write().execute_player_command(
                                            format!("check-sector {} {}", cx, cy),
                                            &mut inbox.write(),
                                        );
                                        let mut batch = VecDeque::with_capacity(4);
                                        let env_r = environ.read();
                                        for line in &env_r.player.terminal.messageHistory[prev_len..] {
                                            batch.push_back(FeedEntry::TermLine(line.clone()));
                                        }
                                        drop(env_r);
                                        push_feed_entries(
                                            batch,
                                            feed,
                                            output_active,
                                            environ,
                                            wiretap_enabled,
                                            shared_monitor,
                                        );
                                    },
                                    "{glyph}"
                                }
                            }
                        }
                        div { class: "legend-row",
                            span { "[M] CORE" }
                            span { "[G] GEN" }
                            span { "[S] SHRIEKER" }
                            span { "[!] ANOMALY" }
                            span { "[X] BLOCKED" }
                        }
                        div { class: "mini-btn-row",
                            button {
                                class: "mini-btn",
                                onclick: move |_| show_sensors.toggle(),
                                if sensors_on {
                                    "SENSORS: ON"
                                } else {
                                    "SENSORS: OFF"
                                }
                            }
                            button {
                                class: "mini-btn",
                                onclick: move |_| {
                                    let prev_len = environ.read().player.terminal.messageHistory.len();
                                    environ.write().execute_player_command(
                                        format!("repair {} {}", fx, fy),
                                        &mut inbox.write(),
                                    );
                                    let mut batch = VecDeque::with_capacity(4);
                                    let env_r = environ.read();
                                    for line in &env_r.player.terminal.messageHistory[prev_len..] {
                                        batch.push_back(FeedEntry::TermLine(line.clone()));
                                    }
                                    drop(env_r);
                                    push_feed_entries(
                                        batch,
                                        feed,
                                        output_active,
                                        environ,
                                        wiretap_enabled,
                                        shared_monitor,
                                    );
                                },
                                "REPAIR ({fx},{fy})"
                            }
                            button {
                                class: "mini-btn",
                                onclick: move |_| {
                                    let env_r = environ.read();
                                    let mut lowest = (MAIN_ROOM_X, MAIN_ROOM_Y, 401.0);
                                    for y in 0..HEIGHT {
                                        for x in 0..WIDTH {
                                            let tot = env_r.floor.sectors[y as usize][x as usize].get_total_integrity();
                                            if tot > 0.0 && tot < lowest.2 {
                                                lowest = (x, y, tot);
                                            }
                                        }
                                    }
                                    focus_x.set(lowest.0);
                                    focus_y.set(lowest.1);
                                },
                                "WEAKEST"
                            }
                        }
                    }

                    if current_outcome != GameOutcome::Ongoing {
                        div { class: "outcome-banner glitch-active",
                            "CONTRACT TERMINATED // {current_outcome:?}"
                        }
                    }
                }
            }

            div { class: "footer-bar",
                span { class: "footer-left", "KESTREL-OAKHAVEN RECOVERY PROXY // MENICILAIN BUS v0.92" }
                div { class: "footer-actions",
                    button {
                        class: "footer-link",
                        onclick: move |_| {
                            let prev_len = environ.read().player.terminal.messageHistory.len();
                            environ.write().execute_player_command("sitrep".to_string(), &mut inbox.write());
                            let mut batch = VecDeque::with_capacity(12);
                            let env_r = environ.read();
                            for line in &env_r.player.terminal.messageHistory[prev_len..] {
                                batch.push_back(FeedEntry::TermLine(line.clone()));
                            }
                            drop(env_r);
                            push_feed_entries(
                                batch,
                                feed,
                                output_active,
                                environ,
                                wiretap_enabled,
                                shared_monitor,
                            );
                        },
                        "SITREP DELTA"
                    }
                    button {
                        class: "footer-link",
                        onclick: move |_| enlarged_panel.set(EnlargedPanel::Telemetry),
                        "AI TERRITORY ROSTER"
                    }
                    button {
                        class: "footer-step",
                        disabled: busy_displaying,
                        onclick: move |_| advance_round(),
                        if busy_displaying {
                            "OUTLOCK (DISPLAYING...)"
                        } else {
                            "OUTLOCK (STEP TICK)"
                        }
                    }
                }
            }
        }
    }
}