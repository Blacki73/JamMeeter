//! Editing a strip's user plugin chain (`StripState::plugins`): pure list
//! logic, kept apart from the engine so it is testable without PipeWire.
//! Slot ids are stable within a strip: never reused while the slot exists,
//! unchanged by moves.

use lm_protocol::{normalize_chain, ChainItem, PluginSlot};

/// Id for a new slot: one above the highest in use.
pub fn next_slot_id(slots: &[PluginSlot]) -> u32 {
    slots.iter().map(|s| s.slot_id + 1).max().unwrap_or(1)
}

/// Insert at `index` (clamped), or append for `None`.
pub fn insert(slots: &mut Vec<PluginSlot>, slot: PluginSlot, index: Option<usize>) {
    let at = index.unwrap_or(slots.len()).min(slots.len());
    slots.insert(at, slot);
}

/// Remove slot `id`; false if there is none.
pub fn remove(slots: &mut Vec<PluginSlot>, id: u32) -> bool {
    let before = slots.len();
    slots.retain(|s| s.slot_id != id);
    slots.len() != before
}

/// Move slot `id` to position `index` (clamped) of the resulting list;
/// false if there is no such slot or nothing changes.
pub fn move_to(slots: &mut Vec<PluginSlot>, id: u32, index: usize) -> bool {
    let Some(from) = slots.iter().position(|s| s.slot_id == id) else { return false };
    let to = index.min(slots.len() - 1);
    if from == to {
        return false;
    }
    let s = slots.remove(from);
    slots.insert(to, s);
    true
}

pub fn find_mut(slots: &mut [PluginSlot], id: u32) -> Option<&mut PluginSlot> {
    slots.iter_mut().find(|s| s.slot_id == id)
}

/// The strip's full effect chain (`StripState::chain`) for `slots`: the
/// order of the plugins is `slots`' own (it decides how the chain is built);
/// the chain only says where gate, compressor and EQ sit among them.
pub fn sync_chain(chain: &[ChainItem], slots: &[PluginSlot]) -> Vec<ChainItem> {
    let mut out = normalize_chain(chain, slots);
    let mut ids = slots.iter().map(|p| ChainItem::Slot(p.slot_id));
    for item in out.iter_mut().filter(|i| !i.is_built_in()) {
        *item = ids.next().expect("normalize_chain lists every slot once");
    }
    out
}

/// Move `item` to `index` (clamped) of the chain. Returns the new chain and
/// the plugin order it implies (slot ids), or `None` if nothing changes.
pub fn move_in_chain(chain: &[ChainItem], slots: &[PluginSlot], item: ChainItem, index: usize) -> Option<(Vec<ChainItem>, Vec<u32>)> {
    let mut c = sync_chain(chain, slots);
    let from = c.iter().position(|i| *i == item)?;
    let to = index.min(c.len() - 1);
    if from == to {
        return None;
    }
    let it = c.remove(from);
    c.insert(to, it);
    let order = c.iter().filter_map(|i| if let ChainItem::Slot(id) = i { Some(*id) } else { None }).collect();
    Some((c, order))
}

/// An FX preset of a strip's chain: plugins as saved (runtime flags off),
/// the chain complete.
pub fn to_preset(chain: &[ChainItem], slots: &[PluginSlot]) -> lm_protocol::FxPreset {
    let plugins = slots
        .iter()
        .map(|p| {
            let mut p = p.clone();
            p.missing = false;
            if let Some(e) = p.external.as_mut() {
                e.connected = false;
            }
            p
        })
        .collect();
    lm_protocol::FxPreset { plugins, chain: sync_chain(chain, slots), switcher_hidden: false }
}

/// A preset's chain for a strip whose slots so far are `old`: fresh slot
/// ids above all of them (an open window or a selection never meets a new
/// slot under an old id), at most one external insert, chain completed.
pub fn from_preset(preset: &lm_protocol::FxPreset, old: &[PluginSlot]) -> (Vec<ChainItem>, Vec<PluginSlot>) {
    let mut next = next_slot_id(old);
    let mut map = Vec::new();
    let mut plugins: Vec<PluginSlot> = Vec::new();
    for p in &preset.plugins {
        if map.iter().any(|(o, _)| *o == p.slot_id) || (p.is_external() && plugins.iter().any(|q| q.is_external())) {
            continue;
        }
        let mut p = p.clone();
        p.missing = false;
        map.push((p.slot_id, next));
        p.slot_id = next;
        next += 1;
        plugins.push(p);
    }
    let chain: Vec<ChainItem> = preset
        .chain
        .iter()
        .filter_map(|i| match i {
            ChainItem::Slot(o) => map.iter().find(|(old, _)| old == o).map(|(_, n)| ChainItem::Slot(*n)),
            b => Some(*b),
        })
        .collect();
    (sync_chain(&chain, &plugins), plugins)
}

/// Put `slots` into the order of `ids` (all of them, any order).
pub fn reorder(slots: &mut [PluginSlot], ids: &[u32]) {
    slots.sort_by_key(|s| ids.iter().position(|&i| i == s.slot_id).unwrap_or(usize::MAX));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slot(id: u32) -> PluginSlot {
        PluginSlot { slot_id: id, uri: format!("urn:{id}"), name: format!("P{id}"), enabled: true, params: Default::default(), missing: false, state: None, external: None }
    }

    fn ids(v: &[PluginSlot]) -> Vec<u32> {
        v.iter().map(|s| s.slot_id).collect()
    }

    #[test]
    fn ids_are_fresh_and_stable() {
        let mut v = Vec::new();
        assert_eq!(next_slot_id(&v), 1);
        for _ in 0..3 {
            let id = next_slot_id(&v);
            insert(&mut v, slot(id), None);
        }
        assert_eq!(ids(&v), [1, 2, 3]);
        assert!(remove(&mut v, 2));
        assert_eq!(next_slot_id(&v), 4, "never below an id in use");
        assert!(!remove(&mut v, 2));
    }

    #[test]
    fn insert_positions_are_clamped() {
        let mut v = vec![slot(1), slot(2)];
        insert(&mut v, slot(3), Some(0));
        insert(&mut v, slot(4), Some(99));
        insert(&mut v, slot(5), Some(2));
        assert_eq!(ids(&v), [3, 1, 5, 2, 4]);
    }

    #[test]
    fn moves_keep_ids_and_report_changes() {
        let mut v = vec![slot(1), slot(2), slot(3)];
        assert!(move_to(&mut v, 3, 0));
        assert_eq!(ids(&v), [3, 1, 2]);
        assert!(move_to(&mut v, 3, 10));
        assert_eq!(ids(&v), [1, 2, 3]);
        assert!(!move_to(&mut v, 3, 2), "already there");
        assert!(!move_to(&mut v, 9, 0), "unknown slot");
    }

    #[test]
    fn built_ins_move_among_the_plugins() {
        use lm_protocol::ChainItem::{Comp, Eq, Gate, Slot};
        let mut slots = vec![slot(1), slot(2)];
        assert_eq!(sync_chain(&[], &slots), [Gate, Comp, Eq, Slot(1), Slot(2)]);
        // EQ between the plugins: their order stays.
        let (c, order) = move_in_chain(&[], &slots, Eq, 3).unwrap();
        assert_eq!(c, [Gate, Comp, Slot(1), Eq, Slot(2)]);
        assert_eq!(order, [1, 2]);
        // A plugin before the gate and behind the other one: order changes.
        let (c, order) = move_in_chain(&c, &slots, Slot(2), 0).unwrap();
        assert_eq!(c, [Slot(2), Gate, Comp, Slot(1), Eq]);
        assert_eq!(order, [2, 1]);
        reorder(&mut slots, &order);
        assert_eq!(slots.iter().map(|s| s.slot_id).collect::<Vec<_>>(), [2, 1]);
        assert_eq!(sync_chain(&c, &slots), c);
        // The plugin order decides; positions of the built-ins stay.
        slots.reverse();
        assert_eq!(sync_chain(&c, &slots), [Slot(1), Gate, Comp, Slot(2), Eq]);
        assert!(move_in_chain(&c, &slots, Gate, 1).is_none(), "already there");
    }

    #[test]
    fn presets_get_fresh_ids_and_keep_their_order() {
        use lm_protocol::ChainItem::{Comp, Eq, Gate, Slot};
        let mut a = slot(1);
        a.missing = true;
        a.params.insert("gain".into(), -6.0);
        let mut ext = PluginSlot::external(2, "x");
        ext.external.as_mut().unwrap().connected = true;
        let preset = to_preset(&[Slot(2), Gate, Comp, Slot(1), Eq], &[ext, a]);
        assert!(!preset.plugins[1].missing && !preset.plugins[0].external.as_ref().unwrap().connected, "runtime flags off");
        assert_eq!(preset.chain, [Slot(2), Gate, Comp, Slot(1), Eq], "chain kept: {:?}", preset.chain);

        // Loaded into a strip with slots up to 7: ids 8, 9, same places.
        let (chain, plugins) = from_preset(&preset, &[slot(3), slot(7)]);
        assert_eq!(ids(&plugins), [8, 9]);
        assert_eq!(plugins[1].params.get("gain"), Some(&-6.0));
        assert_eq!(chain, [Slot(8), Gate, Comp, Slot(9), Eq]);

        // A second external insert (hand-edited file) is dropped.
        let mut twice = preset.clone();
        twice.plugins.push(PluginSlot::external(5, "y"));
        let (_, plugins) = from_preset(&twice, &[]);
        assert_eq!(plugins.iter().filter(|p| p.is_external()).count(), 1);

        // Round trip through TOML.
        let text = toml::to_string_pretty(&preset).unwrap();
        let back: lm_protocol::FxPreset = toml::from_str(&text).unwrap();
        assert_eq!(back, preset, "{text}");
    }
}
