//! Enchant Library (مكتبة التطوير): a craftable block for Starling 0.9.3 /
//! Sunrise. Hold a tool, click the block, a drawn menu lists only the
//! enchantments that fit the held item. The first click only opens the
//! menu (nothing selected, so waiting applies/charges nothing and the
//! menu closes); the second click selects the first row, each further
//! click moves the selection down, and ~4 idle seconds apply the
//! highlighted enchantment
//! at max level directly to the tool for 3 XP levels. Sneak + click
//! cancels. Conflicting enchantments are allowed together (Silk Touch +
//! Fortune, Infinity + Mending). No curses in the list.
//!
//! Recipe: 8 obsidian around 1 diamond.
//!
//! Compatibility (Nightly SDK vs Starling 0.9.3 tree — they diverge in
//! both directions, see BUILD-LOG.md):
//! - Menu drawn with render_gui_post/DrawContext (device-proven in
//!   AtlasCraft/Ore Finder). No GuiLayer, no CommandEvent, no screens.
//! - `right_click_block` fires on the clicking client AND server, so the
//!   client mirrors the menu state for drawing while the server mirrors
//!   the same clicks and applies after the idle deadline in
//!   `server_tick`. No payloads (their typed form diverges).
//! - XP read/deduct goes through vanilla commands via
//!   `host.commands().run_command[_with_output]`, documented in both
//!   trees. The direct handles diverge: Nightly has
//!   `PlayerRef::experience` + `give_levels(-3)` and
//!   `give_experience_points(u32)` (give only), while 0.9.3 documents
//!   `give_experience_points(i32)` with a negative amount removing points
//!   and does not document `give_levels`/`experience` at all. Commands
//!   are the common form: `experience query/add ... levels`. The target
//!   is the player name when it is a plain Brigadier unquoted token
//!   (letters, digits, `_`, `-`, `.`, `+` — Hussein's name has a hyphen),
//!   else the player's UUID, which entity arguments also accept; no
//!   quoting (entity arguments do not take quoted strings).
//! - The enchant itself is a component edit, not a command: v0.1.1's
//!   `execute if items ... run item modify ... set_enchantments` line
//!   failed on the tablet (the XP query before it succeeded, so the
//!   name/target was fine; the obscure execute/item-modify syntax is
//!   the likely unsupported part in Sunrise's command set). Since
//!   v0.1.2 the held stack is edited in place through
//!   `ItemPlace::PlayerHand` + `place.edit` inside `host.transaction`,
//!   merging a `minecraft:enchantments` patch built from the
//!   enchantments seen at click time plus the chosen one at max level.
//!   `apply_components` is the one verb both trees share here (Nightly
//!   hands the closure `&mut ItemStack`, 0.9.3 an `ItemComponentEditor`;
//!   both merge a patch and report refusal as a `Result`). Writing the
//!   component directly checks no compatibility, so conflicts stay
//!   allowed. XP is deducted only after the edit commits.
//! - The enchantment list is a hardcoded table per item category, so
//!   client and server always agree; `host.enchantments()` /
//!   `enchantment_supports` are client-only in Nightly but any-host in
//!   0.9.3, so the server cannot use them in a common form.
//! - The block is data-declared (code registration diverges), like
//!   AtlasStones.
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[allow(unused_imports)] // Commands trait: needed in scope on some SDK trees
use mod_api::{
    BlockMetadata, ClientHost, ClientTickPostEvent, Commands, Compound, Flow, Hand,
    HostBlockStates, HostSide, HostTransaction, Hooks, InteractionResult, ItemPlace, ItemStack,
    JavaString, PlayerLoggedInEvent, PlayerRef, RenderGuiPostEvent, RightClickBlockEvent,
    ServerHost, ServerTickEvent, Tag, Text,
};

const BLOCK_ID: &str = "enchant_library:enchant_library";
const XP_COST: i32 = 3;
const IDLE: Duration = Duration::from_secs(4);
const MENU_IDLE_TICKS: u64 = 80; // ~4s at 20 ticks/s, mirrors IDLE

/// `ItemKey::id` / `PlayerRef::name` return `String`/`Option<String>` in
/// Nightly but `Option<&str>` in Starling 0.9.3. These shims accept both
/// forms so the same source compiles against either SDK (same trick as
/// AtlasStones' text_string shim).
trait IntoOwnedString {
    fn into_owned_string(self) -> Option<String>;
}
impl IntoOwnedString for String {
    fn into_owned_string(self) -> Option<String> {
        Some(self)
    }
}
impl IntoOwnedString for Option<String> {
    fn into_owned_string(self) -> Option<String> {
        self
    }
}
impl IntoOwnedString for Option<&str> {
    fn into_owned_string(self) -> Option<String> {
        self.map(str::to_string)
    }
}

#[derive(Clone, Copy)]
struct Ench {
    id: &'static str,
    name: &'static str,
    max: u32,
}

const fn e(id: &'static str, name: &'static str, max: u32) -> Ench {
    Ench { id, name, max }
}

const SWORD: &[Ench] = &[
    e("minecraft:sharpness", "Sharpness", 5),
    e("minecraft:smite", "Smite", 5),
    e("minecraft:bane_of_arthropods", "Bane of Arthropods", 5),
    e("minecraft:knockback", "Knockback", 2),
    e("minecraft:fire_aspect", "Fire Aspect", 2),
    e("minecraft:looting", "Looting", 3),
    e("minecraft:sweeping_edge", "Sweeping Edge", 3),
    e("minecraft:unbreaking", "Unbreaking", 3),
    e("minecraft:mending", "Mending", 1),
];
const AXE: &[Ench] = &[
    e("minecraft:efficiency", "Efficiency", 5),
    e("minecraft:fortune", "Fortune", 3),
    e("minecraft:silk_touch", "Silk Touch", 1),
    e("minecraft:sharpness", "Sharpness", 5),
    e("minecraft:smite", "Smite", 5),
    e("minecraft:bane_of_arthropods", "Bane of Arthropods", 5),
    e("minecraft:unbreaking", "Unbreaking", 3),
    e("minecraft:mending", "Mending", 1),
];
const MINING: &[Ench] = &[
    e("minecraft:efficiency", "Efficiency", 5),
    e("minecraft:fortune", "Fortune", 3),
    e("minecraft:silk_touch", "Silk Touch", 1),
    e("minecraft:unbreaking", "Unbreaking", 3),
    e("minecraft:mending", "Mending", 1),
];
const BOW: &[Ench] = &[
    e("minecraft:power", "Power", 5),
    e("minecraft:punch", "Punch", 2),
    e("minecraft:flame", "Flame", 1),
    e("minecraft:infinity", "Infinity", 1),
    e("minecraft:unbreaking", "Unbreaking", 3),
    e("minecraft:mending", "Mending", 1),
];
const CROSSBOW: &[Ench] = &[
    e("minecraft:quick_charge", "Quick Charge", 3),
    e("minecraft:multishot", "Multishot", 1),
    e("minecraft:piercing", "Piercing", 4),
    e("minecraft:unbreaking", "Unbreaking", 3),
    e("minecraft:mending", "Mending", 1),
];
const TRIDENT: &[Ench] = &[
    e("minecraft:impaling", "Impaling", 5),
    e("minecraft:loyalty", "Loyalty", 3),
    e("minecraft:riptide", "Riptide", 3),
    e("minecraft:channeling", "Channeling", 1),
    e("minecraft:unbreaking", "Unbreaking", 3),
    e("minecraft:mending", "Mending", 1),
];
const FISHING: &[Ench] = &[
    e("minecraft:lure", "Lure", 3),
    e("minecraft:luck_of_the_sea", "Luck of the Sea", 3),
    e("minecraft:unbreaking", "Unbreaking", 3),
    e("minecraft:mending", "Mending", 1),
];
const SHEARS: &[Ench] = &[
    e("minecraft:efficiency", "Efficiency", 5),
    e("minecraft:silk_touch", "Silk Touch", 1),
    e("minecraft:unbreaking", "Unbreaking", 3),
    e("minecraft:mending", "Mending", 1),
];
const HELMET: &[Ench] = &[
    e("minecraft:protection", "Protection", 4),
    e("minecraft:fire_protection", "Fire Protection", 4),
    e("minecraft:blast_protection", "Blast Protection", 4),
    e("minecraft:projectile_protection", "Projectile Protection", 4),
    e("minecraft:respiration", "Respiration", 3),
    e("minecraft:aqua_affinity", "Aqua Affinity", 1),
    e("minecraft:thorns", "Thorns", 3),
    e("minecraft:unbreaking", "Unbreaking", 3),
    e("minecraft:mending", "Mending", 1),
];
const CHESTPLATE: &[Ench] = &[
    e("minecraft:protection", "Protection", 4),
    e("minecraft:fire_protection", "Fire Protection", 4),
    e("minecraft:blast_protection", "Blast Protection", 4),
    e("minecraft:projectile_protection", "Projectile Protection", 4),
    e("minecraft:thorns", "Thorns", 3),
    e("minecraft:unbreaking", "Unbreaking", 3),
    e("minecraft:mending", "Mending", 1),
];
const LEGGINGS: &[Ench] = &[
    e("minecraft:protection", "Protection", 4),
    e("minecraft:fire_protection", "Fire Protection", 4),
    e("minecraft:blast_protection", "Blast Protection", 4),
    e("minecraft:projectile_protection", "Projectile Protection", 4),
    e("minecraft:swift_sneak", "Swift Sneak", 3),
    e("minecraft:thorns", "Thorns", 3),
    e("minecraft:unbreaking", "Unbreaking", 3),
    e("minecraft:mending", "Mending", 1),
];
const BOOTS: &[Ench] = &[
    e("minecraft:protection", "Protection", 4),
    e("minecraft:fire_protection", "Fire Protection", 4),
    e("minecraft:blast_protection", "Blast Protection", 4),
    e("minecraft:projectile_protection", "Projectile Protection", 4),
    e("minecraft:feather_falling", "Feather Falling", 4),
    e("minecraft:depth_strider", "Depth Strider", 3),
    e("minecraft:frost_walker", "Frost Walker", 2),
    e("minecraft:soul_speed", "Soul Speed", 3),
    e("minecraft:thorns", "Thorns", 3),
    e("minecraft:unbreaking", "Unbreaking", 3),
    e("minecraft:mending", "Mending", 1),
];
const DURABILITY_ONLY: &[Ench] = &[
    e("minecraft:unbreaking", "Unbreaking", 3),
    e("minecraft:mending", "Mending", 1),
];

/// Enchantments that fit the held item, by item id. `None` = the library
/// has nothing for this item. Order matters: `_pickaxe` before `_axe`.
fn options_for(item_id: &str) -> Option<&'static [Ench]> {
    let name = item_id.rsplit(':').next().unwrap_or(item_id);
    let list = match name {
        "bow" => BOW,
        "crossbow" => CROSSBOW,
        "trident" => TRIDENT,
        "fishing_rod" => FISHING,
        "shears" => SHEARS,
        "elytra" | "shield" => DURABILITY_ONLY,
        _ if name.ends_with("_sword") => SWORD,
        _ if name.ends_with("_pickaxe") || name.ends_with("_shovel") || name.ends_with("_hoe") => {
            MINING
        }
        _ if name.ends_with("_axe") => AXE,
        _ if name.ends_with("_helmet") => HELMET,
        _ if name.ends_with("_chestplate") => CHESTPLATE,
        _ if name.ends_with("_leggings") => LEGGINGS,
        _ if name.ends_with("_boots") => BOOTS,
        _ => return None,
    };
    Some(list)
}

fn roman(level: u32) -> &'static str {
    match level {
        1 => "I",
        2 => "II",
        3 => "III",
        4 => "IV",
        5 => "V",
        _ => "",
    }
}

fn display(ench: &Ench) -> String {
    if ench.max <= 1 {
        ench.name.to_string()
    } else {
        format!("{} {}", ench.name, roman(ench.max))
    }
}

/// Enchantments already on the stack, from its `minecraft:enchantments`
/// component patch. Accepts both the vanilla `{levels: {id: level}}`
/// shape and a flat `{id: level}` map, so the already-max check works
/// whichever representation the game hands us.
fn existing_enchantments(stack: &ItemStack) -> Vec<(String, u32)> {
    let mut out = Vec::new();
    let Some(patch) = stack.components().map(|c| c.as_nbt()) else {
        return out;
    };
    let Some(Tag::Compound(component)) =
        patch.get(&JavaString::from("minecraft:enchantments"))
    else {
        return out;
    };
    let levels = match component.get(&JavaString::from("levels")) {
        Some(Tag::Compound(levels)) => levels,
        _ => component,
    };
    for (id, value) in levels.iter() {
        let level = match value {
            Tag::Byte(v) => *v as i64,
            Tag::Short(v) => *v as i64,
            Tag::Int(v) => *v as i64,
            Tag::Long(v) => *v,
            _ => continue,
        };
        if level > 0 {
            out.push((format!("{}", id.to_string_lossy()), level as u32));
        }
    }
    out
}

/// Last integer in the command feedback, e.g. "killer009 has 12
/// experience levels" -> 12. The player name is never a pure number.
fn parse_xp_levels(feedback: &[String]) -> Option<i32> {
    feedback
        .iter()
        .flat_map(|line| line.split_whitespace())
        .filter_map(|token| {
            token
                .trim_matches(|c: char| !c.is_ascii_digit() && c != '-')
                .parse::<i32>()
                .ok()
        })
        .last()
}

/// Player names go into command lines, so only accept Brigadier's
/// unquoted-string charset (letters, digits, `_`, `-`, `.`, `+`).
/// Hussein's name contains a hyphen, which the old vanilla-account
/// charset (`[A-Za-z0-9_]`) wrongly rejected; a hyphen is safe
/// unquoted in an entity argument, and quoting is not an option
/// (entity arguments do not accept quoted strings). Anything outside
/// the charset falls back to the UUID target instead of injecting.
fn safe_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 32
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | '+'))
}

/// Hyphenated UUID text for a player handle's `u128`, the other form
/// an entity command argument accepts.
fn uuid_string(player: u128) -> String {
    format!(
        "{:08x}-{:04x}-{:04x}-{:04x}-{:012x}",
        (player >> 96) as u32,
        (player >> 80) as u16,
        (player >> 64) as u16,
        (player >> 48) as u16,
        player & 0xffff_ffff_ffff,
    )
}

/// Command target for the player: their name when it is a safe
/// unquoted token (the form already proven on device by the XP
/// query), otherwise their UUID.
fn command_target(name: &str, player: u128) -> String {
    if safe_name(name) {
        name.to_string()
    } else {
        uuid_string(player)
    }
}

/// Component patch that sets the stack's `minecraft:enchantments` to
/// everything already on it plus `ench` at max level. The patch
/// replaces the whole component value, so existing enchantments are
/// carried over explicitly; writing the component directly performs
/// no compatibility check, which is what allows conflicts.
fn enchantment_patch(existing: &[(String, u32)], ench: &Ench) -> Compound {
    let mut levels = Compound::default();
    for (id, level) in existing {
        levels.insert(JavaString::from(id.as_str()), Tag::Int(*level as i32));
    }
    levels.insert(JavaString::from(ench.id), Tag::Int(ench.max as i32));
    Compound::from([(
        JavaString::from("minecraft:enchantments"),
        Tag::compound([("levels", Tag::Compound(levels))]),
    )])
}

struct ClientMenu {
    item_id: String,
    options: &'static [Ench],
    /// None right after opening: first click only opens the menu.
    selected: Option<usize>,
    idle_ticks: u64,
}

struct Pending {
    player: u128,
    name: String,
    item_id: String,
    options: &'static [Ench],
    /// None right after opening: mirrors the client menu, so idling
    /// with no selection applies and charges nothing.
    selected: Option<usize>,
    deadline: Instant,
    existing: Vec<(String, u32)>,
}

#[derive(Default)]
struct Mod {
    /// Client-side mirror for drawing the menu.
    menu: Mutex<Option<ClientMenu>>,
    client_last_click: Mutex<Option<Instant>>,
    /// Server-side mirror: applies when the idle deadline passes.
    pending: Mutex<HashMap<u128, Pending>>,
    server_last_click: Mutex<HashMap<u128, Instant>>,
}

fn is_our_block(host: &dyn mod_api::Host, player: PlayerRef, pos: [i32; 3]) -> bool {
    let Some(level) = player.level(host) else {
        return false;
    };
    match level.block_state(host, pos) {
        Some(state) => host
            .block_states()
            .name(state.block())
            .map(|name| name == BLOCK_ID)
            .unwrap_or(false),
        None => false,
    }
}

fn tell(host: &mut dyn ServerHost, player: PlayerRef, message: String) {
    let _ = player.tell(host, Text::literal(message));
}

/// True when this click is a repeat inside the debounce window.
/// `right_click_block` fires once per hand, so one tap arrives twice;
/// handling both would move the selection two steps per tap (the
/// AtlasStones v0.1.3 bug).
fn debounced(last: &mut Option<Instant>) -> bool {
    let now = Instant::now();
    if let Some(prev) = *last {
        if now.duration_since(prev) < Duration::from_millis(400) {
            return true;
        }
    }
    *last = Some(now);
    false
}

/// Next selection for a click on an already-open menu: the first
/// selecting click (second click overall) picks row 0, later clicks
/// move down one row and wrap. Shared by client and server mirrors.
fn next_selection(current: Option<usize>, len: usize) -> usize {
    match current {
        None => 0,
        Some(i) => (i + 1) % len,
    }
}

impl Mod {
    fn client_click(&self, host: &mut dyn ClientHost, event: &mut RightClickBlockEvent<'_>) {
        let Some(player) = host.local_player() else {
            return;
        };
        if !is_our_block(host, player, event.click.pos) {
            return;
        }
        *event.cancellation_result = InteractionResult::Success;
        if debounced(&mut self.client_last_click.lock().unwrap()) {
            return;
        }
        let sneaking = player.entity().is_crouching(host).unwrap_or(false);
        if sneaking {
            *self.menu.lock().unwrap() = None;
            return;
        }
        let item_id = event
            .click
            .stack
            .and_then(|stack| stack.item().id(host).into_owned_string());
        let Some(item_id) = item_id else {
            *self.menu.lock().unwrap() = None;
            return;
        };
        let Some(options) = options_for(&item_id) else {
            *self.menu.lock().unwrap() = None;
            return;
        };
        let mut menu = self.menu.lock().unwrap();
        match menu.as_mut() {
            Some(open) if open.item_id == item_id => {
                open.selected = Some(next_selection(open.selected, open.options.len()));
                open.idle_ticks = 0;
            }
            _ => {
                *menu = Some(ClientMenu {
                    item_id,
                    options,
                    selected: None,
                    idle_ticks: 0,
                });
            }
        }
    }

    fn server_click(&self, host: &mut dyn ServerHost, event: &mut RightClickBlockEvent<'_>) {
        let Some(player) = host.player(event.click.player) else {
            return;
        };
        if !is_our_block(host, player, event.click.pos) {
            return;
        }
        *event.cancellation_result = InteractionResult::Success;
        {
            let mut last = self.server_last_click.lock().unwrap();
            let mut slot = last.get(&event.click.player).copied();
            if debounced(&mut slot) {
                return;
            }
            if let Some(now) = slot {
                last.insert(event.click.player, now);
            }
        }
        let sneaking = player.entity().is_crouching(host).unwrap_or(false);
        if sneaking {
            if self
                .pending
                .lock()
                .unwrap()
                .remove(&event.click.player)
                .is_some()
            {
                tell(host, player, "ألغيت الاختيار.".to_string());
            }
            return;
        }
        let Some(stack) = event.click.stack else {
            tell(host, player, "امسك الأداة بيدك واضغط على المكتبة.".to_string());
            return;
        };
        let Some(item_id) = stack.item().id(host).into_owned_string() else {
            return;
        };
        let Some(options) = options_for(&item_id) else {
            tell(
                host,
                player,
                "هذي ما لها تطويرات في المكتبة. امسك سيف أو معول أو درع مثلًا.".to_string(),
            );
            return;
        };
        let name = player.name(host).into_owned_string().unwrap_or_default();
        let existing = existing_enchantments(stack);
        let mut pending = self.pending.lock().unwrap();
        match pending.get_mut(&event.click.player) {
            Some(open) if open.item_id == item_id => {
                open.selected = Some(next_selection(open.selected, open.options.len()));
                open.deadline = Instant::now() + IDLE;
                open.existing = existing;
                open.name = name;
            }
            _ => {
                pending.insert(
                    event.click.player,
                    Pending {
                        player: event.click.player,
                        name,
                        item_id,
                        options,
                        selected: None,
                        deadline: Instant::now() + IDLE,
                        existing,
                    },
                );
                drop(pending);
                tell(
                    host,
                    player,
                    "فتحت القائمة. اضغط مرة ثانية عشان تختار أول تطوير، وكل ضغطة بعدها تنزّل واحد، وانتظر شوي وبيتطبق (3 مستويات خبرة). إذا انتظرت بدون اختيار بتقفل القائمة وما بينخصم شي. انحنِ واضغط للإلغاء."
                        .to_string(),
                );
            }
        }
    }

    fn apply(&self, host: &mut dyn ServerHost, pending: Pending) {
        let Some(player) = host.player(pending.player) else {
            return;
        };
        // Opened but never selected: idle deadline just closes it.
        let Some(selected) = pending.selected else {
            return;
        };
        let ench = &pending.options[selected];
        let already = pending
            .existing
            .iter()
            .find(|(id, _)| id == ench.id)
            .map(|(_, level)| *level)
            .unwrap_or(0);
        if already >= ench.max {
            tell(
                host,
                player,
                format!("{} موجود عندك بأعلى مستوى، ما خصمت شي.", display(ench)),
            );
            return;
        }
        let target = command_target(&pending.name, pending.player);
        let query = host
            .commands()
            .run_command_with_output(&format!("experience query {target} levels"));
        let Some(levels) = query
            .success
            .then(|| parse_xp_levels(&query.feedback))
            .flatten()
        else {
            tell(
                host,
                player,
                "ما قدرت أقرأ خبرتك (خطأ تقني)، ما طبقت شي وما خصمت شي.".to_string(),
            );
            return;
        };
        if levels < XP_COST {
            tell(
                host,
                player,
                format!("خبرتك ما تكفي: تحتاج {XP_COST} مستويات وعندك {levels}."),
            );
            return;
        }
        // Edit the held stack's enchantments component in place. This
        // replaces v0.1.1's `execute if items ... item modify` command
        // line, which failed on the tablet after the XP query above
        // had already succeeded. The patch carries the enchantments
        // seen at click time plus the chosen one at max level, and
        // writing the component checks no compatibility, so conflicts
        // can share the tool. `apply_components` is the shared verb:
        // Nightly's edit closure gets `&mut ItemStack`, 0.9.3's an
        // `ItemComponentEditor`, and both merge a patch this way.
        let patch = enchantment_patch(&pending.existing, ench);
        let place = ItemPlace::PlayerHand {
            player: pending.player,
            hand: Hand::Main,
        };
        let mut staged = false;
        let edited = host.transaction(|host, tx| {
            place.edit(host, tx, |editor| {
                staged = editor.apply_components(&patch).is_ok();
            })
        });
        if !matches!(edited, Ok(())) || !staged {
            tell(
                host,
                player,
                "ما تطبق التطوير (خطأ تقني)، ما خصمت شي. تأكد إن الأداة بيدك وجرّب مرة ثانية."
                    .to_string(),
            );
            return;
        }
        // Deduct only after the edit committed. If the name form
        // fails, retry once with the UUID form (and vice versa)
        // before reporting, so a successful apply is not left unpaid
        // over a target-spelling problem.
        let deduct = |host: &mut dyn ServerHost, target: &str| {
            host.commands()
                .run_command(&format!("experience add {target} -{XP_COST} levels"))
        };
        let paid = deduct(host, &target) || {
            let other = if target == pending.name {
                uuid_string(pending.player)
            } else {
                pending.name.clone()
            };
            other != target && safe_name(&other) && deduct(host, &other)
        };
        if paid {
            tell(host, player, format!("{} ✓", display(ench)));
            tell(
                host,
                player,
                format!("انحط على أداتك، خصمت {XP_COST} مستويات خبرة."),
            );
        } else {
            tell(
                host,
                player,
                format!(
                    "{} ✓ انحط على أداتك، بس ما قدرت أخصم الخبرة (خطأ تقني).",
                    display(ench)
                ),
            );
        }
    }
}

#[mod_api::sunrise_mod]
impl Hooks for Mod {
    fn player_logged_in(&self, host: &mut dyn ServerHost, event: &mut PlayerLoggedInEvent<'_>) {
        if let Some(player) = host.player(event.player) {
            let _ = player.tell(
                host,
                Text::literal("مكتبة التطوير جاهزة 📚 اصنعها بأوبسيديان حول دايموند"),
            );
        }
    }

    fn right_click_block(&self, host: HostSide, event: &mut RightClickBlockEvent<'_>) -> Flow {
        if event.click.hand != Hand::Main {
            return Flow::Continue;
        }
        let before = *event.cancellation_result;
        match host {
            HostSide::Client(host) => self.client_click(host, event),
            HostSide::Server(host) => self.server_click(host, event),
        }
        if *event.cancellation_result != before {
            Flow::Cancel
        } else {
            Flow::Continue
        }
    }

    fn client_tick_post(&self, host: &mut dyn ClientHost, _event: &mut ClientTickPostEvent) {
        let mut menu = self.menu.lock().unwrap();
        if !host.playing() {
            *menu = None;
            return;
        }
        if let Some(open) = menu.as_mut() {
            open.idle_ticks += 1;
            if open.idle_ticks > MENU_IDLE_TICKS {
                *menu = None;
            }
        }
    }

    fn server_tick(&self, host: &mut dyn ServerHost, _event: &mut ServerTickEvent<'_>) {
        let now = Instant::now();
        let due: Vec<Pending> = {
            let mut pending = self.pending.lock().unwrap();
            let keys: Vec<u128> = pending
                .iter()
                .filter(|(_, p)| p.deadline <= now)
                .map(|(uuid, _)| *uuid)
                .collect();
            keys.into_iter()
                .filter_map(|uuid| pending.remove(&uuid))
                .collect()
        };
        for pending in due {
            self.apply(host, pending);
        }
    }

    fn render_gui_post(&self, _host: &dyn ClientHost, event: &mut RenderGuiPostEvent<'_>) {
        let menu = self.menu.lock().unwrap();
        let Some(open) = menu.as_ref() else {
            return;
        };
        let draw = &mut *event.draw;
        let [sw, sh] = draw.size();
        let header = format!("Enchant Library ({XP_COST} XP)");
        let footer = "انحنِ واضغط للإلغاء";
        let rows: Vec<String> = open.options.iter().map(display).collect();
        let content_w = rows
            .iter()
            .chain([&header])
            .map(|line| draw.text_width(line))
            .fold(0.0f32, f32::max);
        let panel_w = content_w + 34.0;
        let row_h = 12.0;
        let panel_h = 16.0 + row_h * rows.len() as f32 + 14.0;
        let px = (sw - panel_w) / 2.0;
        let py = ((sh - panel_h) / 2.0).max(4.0);
        draw.fill([px, py, panel_w, panel_h], 0xD8101418);
        draw.fill([px, py, panel_w, 1.0], 0xFFB388FF);
        draw.fill([px, py + panel_h - 1.0, panel_w, 1.0], 0xFFB388FF);
        draw.fill([px, py, 1.0, panel_h], 0xFFB388FF);
        draw.fill([px + panel_w - 1.0, py, 1.0, panel_h], 0xFFB388FF);
        draw.text(&header, [px + 8.0, py + 4.0], 0xFFB388FF, true);
        for (i, row) in rows.iter().enumerate() {
            let ry = py + 16.0 + i as f32 * row_h;
            if Some(i) == open.selected {
                draw.fill([px + 2.0, ry - 1.0, panel_w - 4.0, row_h], 0xFF37474F);
                draw.text(">", [px + 6.0, ry + 1.0], 0xFFFFD83D, true);
            }
            let color = if Some(i) == open.selected {
                0xFFFFFFFF
            } else {
                0xFFB0BEC5
            };
            draw.text(row, [px + 16.0, ry + 1.0], color, true);
        }
        let footer_w = draw.text_width(footer);
        draw.text(
            footer,
            [px + panel_w - 8.0 - footer_w, py + panel_h - 12.0],
            0xFF90A4AE,
            true,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn categories() {
        assert_eq!(options_for("minecraft:diamond_sword").unwrap().len(), 9);
        // pickaxe must not fall into the axe list
        let pick = options_for("minecraft:diamond_pickaxe").unwrap();
        assert!(pick.iter().any(|e| e.id == "minecraft:fortune"));
        assert!(!pick.iter().any(|e| e.id == "minecraft:sharpness"));
        let bow = options_for("minecraft:bow").unwrap();
        assert!(bow.iter().any(|e| e.id == "minecraft:infinity"));
        assert!(bow.iter().any(|e| e.id == "minecraft:mending"));
        assert!(options_for("minecraft:dirt").is_none());
        assert!(options_for("minecraft:elytra").is_some());
        assert!(options_for("minecraft:shield").is_some());
        // no curses anywhere
        for item in [
            "minecraft:diamond_sword",
            "minecraft:diamond_helmet",
            "minecraft:diamond_boots",
        ] {
            for ench in options_for(item).unwrap() {
                assert!(!ench.id.contains("curse"), "{}", ench.id);
            }
        }
    }

    #[test]
    fn first_click_only_opens() {
        // No selection after opening; second click picks row 0, then
        // clicks walk down and wrap.
        assert_eq!(next_selection(None, 9), 0);
        assert_eq!(next_selection(Some(0), 9), 1);
        assert_eq!(next_selection(Some(8), 9), 0);
    }

    #[test]
    fn display_names() {
        assert_eq!(
            display(&e("minecraft:sharpness", "Sharpness", 5)),
            "Sharpness V"
        );
        assert_eq!(display(&e("minecraft:mending", "Mending", 1)), "Mending");
    }

    #[test]
    fn xp_parse_and_name_guard() {
        assert_eq!(
            parse_xp_levels(&["killer009 has 12 experience levels".to_string()]),
            Some(12)
        );
        assert_eq!(parse_xp_levels(&[]), None);
        assert!(safe_name("killer009"));
        // Hyphens are valid in Brigadier unquoted strings; Hussein's
        // name has one and must not be rejected.
        assert!(safe_name("killer-009"));
        assert!(!safe_name("a b"));
        assert!(!safe_name("x;kill"));
        assert!(!safe_name(""));
        assert_eq!(command_target("killer-009", 0), "killer-009");
        assert_eq!(
            command_target("a b", 0x0011_2233_4455_6677_8899_aabb_ccdd_eeff),
            "00112233-4455-6677-8899-aabbccddeeff"
        );
    }

    #[test]
    fn patch_keeps_existing_and_adds_max() {
        // A conflicting pair survives: existing Fortune stays, Silk
        // Touch is added at max, and re-applying raises the level.
        let existing = vec![
            ("minecraft:fortune".to_string(), 3),
            ("minecraft:efficiency".to_string(), 2),
        ];
        let patch = enchantment_patch(&existing, &e("minecraft:silk_touch", "Silk Touch", 1));
        let Some(Tag::Compound(component)) =
            patch.get(&JavaString::from("minecraft:enchantments"))
        else {
            panic!("patch has no enchantments component");
        };
        let Some(Tag::Compound(levels)) = component.get(&JavaString::from("levels")) else {
            panic!("component has no levels");
        };
        assert_eq!(
            levels.get(&JavaString::from("minecraft:fortune")),
            Some(&Tag::Int(3))
        );
        assert_eq!(
            levels.get(&JavaString::from("minecraft:silk_touch")),
            Some(&Tag::Int(1))
        );
        let patch = enchantment_patch(&existing, &e("minecraft:efficiency", "Efficiency", 5));
        let Some(Tag::Compound(component)) =
            patch.get(&JavaString::from("minecraft:enchantments"))
        else {
            panic!("patch has no enchantments component");
        };
        let Some(Tag::Compound(levels)) = component.get(&JavaString::from("levels")) else {
            panic!("component has no levels");
        };
        assert_eq!(
            levels.get(&JavaString::from("minecraft:efficiency")),
            Some(&Tag::Int(5))
        );
    }
}
