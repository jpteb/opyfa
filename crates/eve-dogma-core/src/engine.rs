//! Multi-pass EVE Online Dogma calculation engine.

use std::collections::{BTreeMap, HashMap};

use crate::cap_sim::{simulate_capacitor, CapConsumer};
use crate::constants::{attrs, categories, effects, groups};
use crate::fit::{FitState, ModuleState, SlotType};
use crate::graph::{FitCombatProfile, OffensiveEwar, WeaponProfile};
use crate::heat_sim::{default_heat_attenuation, simulate_rack_heat, RackHeatConfig, RackHeatModule};
use crate::sde::{ModifierDomain, ModifierFunc, ModifierOp, SdeBundle};
use crate::stats::{
    DefenseStats, DroneStats, FitWarning, FittingResources, LayerStats, MiningStats,
    ModuleComputedStats, NavigationStats, OffenseStats, ResistanceProfile, ShipStats,
    TargetingStats,
};

const STACKING_CONSTANT: f64 = 2.67;

/// Internal identifier for a simulation node inside a single fit evaluation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum NodeId {
    Char,
    Ship,
    Skill(u32),
    Module(usize),
    Charge(usize),
    Drone(usize),
    Implant(usize),
    Booster(usize),
    Projected(usize, usize),
    ProjectedCharge(usize, usize),
    CommandBurst(usize),
    CommandCharge(usize),
}

#[derive(Debug, Clone)]
struct ItemNode {
    id: NodeId,
    type_id: u32,
    group_id: u32,
    category_id: u32,
    state: ModuleState,
    base_attrs: HashMap<u32, f64>,
    attrs: HashMap<u32, f64>,
    required_skills: Vec<u32>,
    paired_node: Option<NodeId>,
    /// True for nodes pre-solved from an external saved fit (Projected / Command fit).
    /// Frozen nodes do not re-apply Item/Other self-modifiers during the target fit's solve.
    frozen: bool,
}

impl ItemNode {
    fn attr(&self, sde: &SdeBundle, attr_id: u32) -> f64 {
        if let Some(&v) = self.attrs.get(&attr_id) {
            return v;
        }
        if let Some(&v) = self.base_attrs.get(&attr_id) {
            return v;
        }
        sde.numeric
            .dogma_attributes
            .get(&attr_id)
            .map(|a| a.default_value)
            .unwrap_or(0.0)
    }

    fn reset_to_base(&mut self) {
        self.attrs = self.base_attrs.clone();
    }
}

#[derive(Debug, Clone)]
struct PendingModifier {
    target: NodeId,
    modified_attr: u32,
    op: ModifierOp,
    value: f64,
    stacking_exempt: bool,
}

/// Stateless-per-calculation Dogma solver holding an immutable `SdeBundle` in memory.
pub struct DogmaEngine {
    sde: SdeBundle,
}

impl DogmaEngine {
    pub fn new(sde: SdeBundle) -> Self {
        Self { sde }
    }

    pub fn sde(&self) -> &SdeBundle {
        &self.sde
    }

    /// Evaluate a `FitState` against the loaded SDE bundle and return a full `ShipStats` snapshot.
    pub fn calculate(&self, fit: &FitState) -> ShipStats {
        self.calculate_with_external(fit, &[], &[])
    }

    /// Resolve effective module states enforcing EVE Online activation exclusivity:
    /// 1. While a Cloaking Device (group 330) is active, no other module may be active
    ///    (all other active/overheated modules are treated as `Online`).
    /// 2. At most `max_group_active` modules in any limited group (notably group 46
    ///    Propulsion Modules: Afterburners & Microwarpdrives, limit 1) may be active at once.
    fn effective_module_states(&self, fit: &FitState) -> Vec<ModuleState> {
        let mut states: Vec<ModuleState> = fit.modules.iter().map(|m| m.state).collect();

        // 1. Cloak exclusivity: if any cloak is active, only the first active cloak stays active
        // and all other active/overheated modules drop to Online.
        let active_cloak_idx = fit
            .modules
            .iter()
            .enumerate()
            .find(|&(_, m)| {
                m.state.is_active_or_higher() && self.sde.is_cloaking_device(m.type_id)
            })
            .map(|(idx, _)| idx);

        if let Some(cloak_idx) = active_cloak_idx {
            for (idx, st) in states.iter_mut().enumerate() {
                if idx != cloak_idx && st.is_active_or_higher() {
                    *st = ModuleState::Online;
                }
            }
            return states;
        }

        // 2. Per-group maxGroupActive enforcement (e.g. only 1 Propulsion Module active at once).
        let mut active_per_group: HashMap<u32, u32> = HashMap::new();
        for (idx, m) in fit.modules.iter().enumerate() {
            if !states[idx].is_active_or_higher() {
                continue;
            }
            let Some(rec) = self.sde.numeric.types.get(&m.type_id) else {
                continue;
            };
            if let Some(limit) = self.sde.max_group_active(m.type_id) {
                let count = active_per_group.entry(rec.group_id).or_insert(0);
                if *count >= limit {
                    states[idx] = ModuleState::Online;
                } else {
                    *count += 1;
                }
            }
        }

        states
    }

    /// Solve a standalone fit (hull, skills, modules/charges, drones, implants, boosters — no
    /// recursion into external fits) and return its converged Dogma nodes so external ships can
    /// project hull/skill/rig/implant-bonused modules and command bursts onto a target fit.
    fn solve_fit_nodes_standalone(&self, fit: &FitState) -> Option<HashMap<NodeId, ItemNode>> {
        let ship_rec = self.sde.numeric.types.get(&fit.ship_type_id)?;
        let mut nodes: HashMap<NodeId, ItemNode> = HashMap::new();
        let eff_states = self.effective_module_states(fit);

        let mut char_base = HashMap::new();
        char_base.insert(attrs::MAX_ACTIVE_DRONES, 0.0);
        char_base.insert(attrs::MAX_LOCKED_TARGETS, 2.0);
        nodes.insert(
            NodeId::Char,
            ItemNode {
                id: NodeId::Char,
                type_id: 1373,
                group_id: 1,
                category_id: 1,
                state: ModuleState::Online,
                base_attrs: char_base.clone(),
                attrs: char_base,
                required_skills: Vec::new(),
                paired_node: None,
                frozen: false,
            },
        );

        let ship_node = self.make_node(
            NodeId::Ship,
            ship_rec.type_id,
            ModuleState::Online,
            None,
            None,
        );
        nodes.insert(NodeId::Ship, ship_node);

        for t in self.sde.numeric.types.values() {
            if t.category_id == categories::SKILL {
                let lvl = fit.skills.level_for(t.type_id) as f64;
                let mut node = self.make_node(
                    NodeId::Skill(t.type_id),
                    t.type_id,
                    ModuleState::Online,
                    None,
                    None,
                );
                node.base_attrs.insert(attrs::SKILL_LEVEL, lvl);
                node.attrs.insert(attrs::SKILL_LEVEL, lvl);
                nodes.insert(NodeId::Skill(t.type_id), node);
            }
        }

        for (idx, m) in fit.modules.iter().enumerate() {
            if !self.sde.numeric.types.contains_key(&m.type_id) {
                continue;
            }
            let st = eff_states[idx];
            let charge_node_id = m
                .charge_type_id
                .filter(|cid| self.sde.numeric.types.contains_key(cid))
                .map(|_| NodeId::Charge(idx));
            let mod_node = self.make_node(
                NodeId::Module(idx),
                m.type_id,
                st,
                Some(&m.mutaplasmid_overrides),
                charge_node_id,
            );
            nodes.insert(NodeId::Module(idx), mod_node);
            if let (Some(cid), Some(cnid)) = (m.charge_type_id, charge_node_id) {
                let charge_node =
                    self.make_node(cnid, cid, st, None, Some(NodeId::Module(idx)));
                nodes.insert(cnid, charge_node);
            }
        }

        for (idx, imp) in fit.implants.iter().enumerate() {
            if !self.sde.numeric.types.contains_key(&imp.type_id) {
                continue;
            }
            let st = if imp.active {
                ModuleState::Online
            } else {
                ModuleState::Offline
            };
            nodes.insert(
                NodeId::Implant(idx),
                self.make_node(NodeId::Implant(idx), imp.type_id, st, None, None),
            );
        }

        for (idx, bst) in fit.boosters.iter().enumerate() {
            if !self.sde.numeric.types.contains_key(&bst.type_id) {
                continue;
            }
            let st = if bst.active {
                ModuleState::Online
            } else {
                ModuleState::Offline
            };
            nodes.insert(
                NodeId::Booster(idx),
                self.make_node(NodeId::Booster(idx), bst.type_id, st, None, None),
            );
        }

        for _pass in 0..4 {
            let pending = self.collect_modifiers(&nodes);
            for node in nodes.values_mut() {
                node.reset_to_base();
            }
            self.apply_modifiers(&mut nodes, pending);
        }

        Some(nodes)
    }

    fn module_has_target_effect(&self, type_id: u32) -> bool {
        let Some(td) = self.sde.numeric.type_dogma.get(&type_id) else {
            return false;
        };
        td.effects.iter().any(|&(eid, _)| {
            self.sde
                .numeric
                .dogma_effects
                .get(&eid)
                .map(|e| e.effect_category == effects::CAT_TARGET)
                .unwrap_or(false)
        })
    }

    /// Evaluate a `FitState` with optional external saved fits projected onto it (`projected_source_fits`)
    /// or providing fleet command bursts (`command_source_fits`). Each external fit is first solved
    /// standalone so its real hull, skill, rig, Mindlink implant, and charge bonuses apply accurately.
    pub fn calculate_with_external(
        &self,
        fit: &FitState,
        projected_source_fits: &[(FitState, u32)],
        command_source_fits: &[(FitState, u32)],
    ) -> ShipStats {
        self.calculate_with_graph_profile(fit, projected_source_fits, command_source_fits)
            .0
    }

    /// Evaluate a `FitState` and also return the solved `FitCombatProfile` (per-weapon profiles,
    /// offensive EWAR, and capacitor consumers) for Fit Graphs.
    pub fn calculate_with_graph_profile(
        &self,
        fit: &FitState,
        projected_source_fits: &[(FitState, u32)],
        command_source_fits: &[(FitState, u32)],
    ) -> (ShipStats, FitCombatProfile) {
        let mut warnings = Vec::new();

        // Check hull existence (missing-type graceful degradation)
        let Some(ship_rec) = self.sde.numeric.types.get(&fit.ship_type_id) else {
            warnings.push(FitWarning::MissingHull {
                type_id: fit.ship_type_id,
                message: format!(
                    "Ship hull type_id {} does not exist in SDE build {} ({})",
                    fit.ship_type_id, self.sde.build, self.sde.label
                ),
            });
            let ship_name = format!("Unknown Hull #{}", fit.ship_type_id);
            let stats = ShipStats {
                sde_build: self.sde.build,
                sde_label: self.sde.label.clone(),
                ship_type_id: fit.ship_type_id,
                ship_name: ship_name.clone(),
                fitting: FittingResources::default(),
                offense: OffenseStats::default(),
                mining: MiningStats::default(),
                defense: DefenseStats::default(),
                capacitor: Default::default(),
                targeting: TargetingStats::default(),
                navigation: NavigationStats::default(),
                drones: DroneStats::default(),
                module_stats: fit
                    .modules
                    .iter()
                    .enumerate()
                    .map(|(i, m)| ModuleComputedStats {
                        module_index: i,
                        type_id: m.type_id,
                        available: false,
                        ..Default::default()
                    })
                    .collect(),
                warnings,
            };
            let profile = FitCombatProfile {
                fit_id: fit.id.clone(),
                fit_name: fit.name.clone(),
                ship_name,
                stats: stats.clone(),
                weapons: Vec::new(),
                ewar: Vec::new(),
                cap_consumers: Vec::new(),
                max_weapon_range_m: 0.0,
            };
            return (stats, profile);
        };

        // 1. Build simulation node graph
        let mut nodes: HashMap<NodeId, ItemNode> = HashMap::new();

        // Character node
        let mut char_base = HashMap::new();
        char_base.insert(attrs::MAX_ACTIVE_DRONES, 0.0);
        char_base.insert(attrs::MAX_LOCKED_TARGETS, 2.0);
        char_base.insert(attrs::DRONE_CONTROL_DISTANCE, 20_000.0);
        nodes.insert(
            NodeId::Char,
            ItemNode {
                id: NodeId::Char,
                type_id: 1373,
                group_id: 1,
                category_id: 1,
                state: ModuleState::Online,
                base_attrs: char_base.clone(),
                attrs: char_base,
                required_skills: Vec::new(),
                paired_node: None,
                frozen: false,
            },
        );

        // Ship hull node
        let ship_node = self.make_node(
            NodeId::Ship,
            ship_rec.type_id,
            ModuleState::Online,
            None,
            None,
        );
        nodes.insert(NodeId::Ship, ship_node);

        // Skill nodes (all skill types in SDE initialized from SkillProfile)
        for t in self.sde.numeric.types.values() {
            if t.category_id == categories::SKILL {
                let lvl = fit.skills.level_for(t.type_id) as f64;
                let mut node = self.make_node(
                    NodeId::Skill(t.type_id),
                    t.type_id,
                    ModuleState::Online,
                    None,
                    None,
                );
                node.base_attrs.insert(attrs::SKILL_LEVEL, lvl);
                node.attrs.insert(attrs::SKILL_LEVEL, lvl);
                nodes.insert(NodeId::Skill(t.type_id), node);
            }
        }

        // Track module availability for graceful degradation
        let mut module_available = vec![false; fit.modules.len()];
        let eff_states = self.effective_module_states(fit);

        // Fitted modules & paired charges
        for (idx, m) in fit.modules.iter().enumerate() {
            if !self.sde.numeric.types.contains_key(&m.type_id) {
                warnings.push(FitWarning::MissingType {
                    type_id: m.type_id,
                    slot: m.slot,
                    index: idx,
                    message: format!(
                        "Module type_id {} is unavailable in SDE {} ({})",
                        m.type_id, self.sde.build, self.sde.label
                    ),
                });
                continue;
            }
            module_available[idx] = true;
            let st = eff_states[idx];

            let charge_node_id = m.charge_type_id.and_then(|cid| {
                if self.sde.numeric.types.contains_key(&cid) {
                    Some(NodeId::Charge(idx))
                } else {
                    warnings.push(FitWarning::MissingType {
                        type_id: cid,
                        slot: m.slot,
                        index: idx,
                        message: format!(
                            "Charge type_id {} is unavailable in SDE {} ({})",
                            cid, self.sde.build, self.sde.label
                        ),
                    });
                    None
                }
            });

            let mod_node = self.make_node(
                NodeId::Module(idx),
                m.type_id,
                st,
                Some(&m.mutaplasmid_overrides),
                charge_node_id,
            );
            nodes.insert(NodeId::Module(idx), mod_node);

            if let (Some(cid), Some(cnid)) = (m.charge_type_id, charge_node_id) {
                let charge_node =
                    self.make_node(cnid, cid, st, None, Some(NodeId::Module(idx)));
                nodes.insert(cnid, charge_node);
            }
        }

        // Drones
        for (idx, d) in fit.drones.iter().enumerate() {
            if !self.sde.numeric.types.contains_key(&d.type_id) {
                warnings.push(FitWarning::MissingType {
                    type_id: d.type_id,
                    slot: SlotType::Drone,
                    index: idx,
                    message: format!(
                        "Drone type_id {} is unavailable in SDE {} ({})",
                        d.type_id, self.sde.build, self.sde.label
                    ),
                });
                continue;
            }
            let st = if d.active_count > 0 {
                ModuleState::Active
            } else {
                ModuleState::Offline
            };
            let drone_node = self.make_node(NodeId::Drone(idx), d.type_id, st, None, None);
            nodes.insert(NodeId::Drone(idx), drone_node);
        }

        // Implants
        for (idx, imp) in fit.implants.iter().enumerate() {
            if !self.sde.numeric.types.contains_key(&imp.type_id) {
                warnings.push(FitWarning::MissingType {
                    type_id: imp.type_id,
                    slot: SlotType::Implant,
                    index: idx,
                    message: format!(
                        "Implant type_id {} is unavailable in SDE {} ({})",
                        imp.type_id, self.sde.build, self.sde.label
                    ),
                });
                continue;
            }
            let st = if imp.active {
                ModuleState::Online
            } else {
                ModuleState::Offline
            };
            let node = self.make_node(NodeId::Implant(idx), imp.type_id, st, None, None);
            nodes.insert(NodeId::Implant(idx), node);
        }

        // Boosters
        for (idx, bst) in fit.boosters.iter().enumerate() {
            if !self.sde.numeric.types.contains_key(&bst.type_id) {
                warnings.push(FitWarning::MissingType {
                    type_id: bst.type_id,
                    slot: SlotType::Booster,
                    index: idx,
                    message: format!(
                        "Booster type_id {} is unavailable in SDE {} ({})",
                        bst.type_id, self.sde.build, self.sde.label
                    ),
                });
                continue;
            }
            let st = if bst.active {
                ModuleState::Online
            } else {
                ModuleState::Offline
            };
            let node = self.make_node(NodeId::Booster(idx), bst.type_id, st, None, None);
            nodes.insert(NodeId::Booster(idx), node);
        }

        // Standalone Projected external modules / effects
        for (idx, proj) in fit.projected.iter().enumerate() {
            if !proj.active || proj.count == 0 {
                continue;
            }
            if !self.sde.numeric.types.contains_key(&proj.type_id) {
                continue;
            }
            let copies = (proj.count as usize).min(20);
            for c in 0..copies {
                let charge_nid = proj
                    .charge_type_id
                    .filter(|cid| self.sde.numeric.types.contains_key(cid))
                    .map(|_| NodeId::ProjectedCharge(idx, c));
                let node = self.make_node(
                    NodeId::Projected(idx, c),
                    proj.type_id,
                    ModuleState::Active,
                    None,
                    charge_nid,
                );
                nodes.insert(NodeId::Projected(idx, c), node);
                if let (Some(cid), Some(cnid)) = (proj.charge_type_id, charge_nid) {
                    let cnode = self.make_node(
                        cnid,
                        cid,
                        ModuleState::Active,
                        None,
                        Some(NodeId::Projected(idx, c)),
                    );
                    nodes.insert(cnid, cnode);
                }
            }
        }

        // Projected Saved Fits (solved standalone so real hull/skill/rig/implant bonuses apply)
        let mut proj_slot = fit.projected.len();
        for (src_fit, count) in projected_source_fits {
            if *count == 0 {
                continue;
            }
            let Some(src_nodes) = self.solve_fit_nodes_standalone(src_fit) else {
                continue;
            };
            let copies = (*count as usize).min(20);
            for (midx, m) in src_fit.modules.iter().enumerate() {
                if !m.state.is_active_or_higher() {
                    continue;
                }
                if self.sde.has_effect(m.type_id, effects::TURRET_FITTED)
                    || self.sde.has_effect(m.type_id, effects::LAUNCHER_FITTED)
                {
                    continue;
                }
                if !self.module_has_target_effect(m.type_id) {
                    continue;
                }
                let Some(src_node) = src_nodes.get(&NodeId::Module(midx)) else {
                    continue;
                };
                for c in 0..copies {
                    let nid = NodeId::Projected(proj_slot, c);
                    nodes.insert(
                        nid,
                        ItemNode {
                            id: nid,
                            type_id: src_node.type_id,
                            group_id: src_node.group_id,
                            category_id: src_node.category_id,
                            state: ModuleState::Active,
                            base_attrs: src_node.attrs.clone(),
                            attrs: src_node.attrs.clone(),
                            required_skills: src_node.required_skills.clone(),
                            paired_node: None,
                            frozen: true,
                        },
                    );
                }
                proj_slot += 1;
            }
        }

        // Standalone Fleet Command Bursts
        for (idx, cmd) in fit.command_bursts.iter().enumerate() {
            if !cmd.active || cmd.count == 0 {
                continue;
            }
            if !self.sde.numeric.types.contains_key(&cmd.type_id) {
                continue;
            }
            let charge_nid = cmd
                .charge_type_id
                .filter(|cid| self.sde.numeric.types.contains_key(cid))
                .map(|_| NodeId::CommandCharge(idx));
            let node = self.make_node(
                NodeId::CommandBurst(idx),
                cmd.type_id,
                ModuleState::Active,
                None,
                charge_nid,
            );
            nodes.insert(NodeId::CommandBurst(idx), node);
            if let (Some(cid), Some(cnid)) = (cmd.charge_type_id, charge_nid) {
                let cnode = self.make_node(
                    cnid,
                    cid,
                    ModuleState::Active,
                    None,
                    Some(NodeId::CommandBurst(idx)),
                );
                nodes.insert(cnid, cnode);
            }
        }

        // Fleet Command Saved Fits (solved standalone so real Command Ship hull + Mindlink + skill bonuses apply)
        let mut cmd_slot = fit.command_bursts.len();
        for (src_fit, count) in command_source_fits {
            if *count == 0 {
                continue;
            }
            let Some(src_nodes) = self.solve_fit_nodes_standalone(src_fit) else {
                continue;
            };
            for (midx, m) in src_fit.modules.iter().enumerate() {
                if !m.state.is_active_or_higher() {
                    continue;
                }
                let Some(src_node) = src_nodes.get(&NodeId::Module(midx)) else {
                    continue;
                };
                let has_warfare_buff = [
                    attrs::WARFARE_BUFF_1_ID,
                    attrs::WARFARE_BUFF_2_ID,
                    attrs::WARFARE_BUFF_3_ID,
                    attrs::WARFARE_BUFF_4_ID,
                ]
                .iter()
                .any(|&aid| src_node.attr(&self.sde, aid).round() as u32 > 0);
                if !has_warfare_buff {
                    continue;
                }
                let nid = NodeId::CommandBurst(cmd_slot);
                nodes.insert(
                    nid,
                    ItemNode {
                        id: nid,
                        type_id: src_node.type_id,
                        group_id: src_node.group_id,
                        category_id: src_node.category_id,
                        state: ModuleState::Active,
                        base_attrs: src_node.attrs.clone(),
                        attrs: src_node.attrs.clone(),
                        required_skills: src_node.required_skills.clone(),
                        paired_node: None,
                        frozen: true,
                    },
                );
                cmd_slot += 1;
            }
        }

        // 2. Multi-pass Dogma modifier solver (4 passes):
        // Pass 1 resolves skill self-scaling (`attr *= skillLevel` in real CCP SDE) & item modifiers;
        // Pass 2 resolves pirate implant set multipliers & skill/booster/hull/charge modifiers;
        // Pass 3 resolves module/rig/implant/subsystem modifiers onto Ship & modules;
        // Pass 4 ensures deep chains (Skill -> Implant -> Module -> Ship) fully converge.
        for _pass in 0..4 {
            let pending = self.collect_modifiers(&nodes);
            for node in nodes.values_mut() {
                node.reset_to_base();
            }
            self.apply_modifiers(&mut nodes, pending);
        }

        // 3. Special iterative effects
        // 3a. Propulsion module velocity boost: maxVelocity *= 1 + (speedFactor/100) * (speedBoostFactor / shipMass)
        self.apply_propulsion_modules(&mut nodes);

        // 3b. Reactive Armor Hardener convergence against incoming damage profile
        let rah_res = self.apply_reactive_armor_hardener(&mut nodes, fit);

        // 4. Aggregate ShipStats
        self.collect_ship_stats(fit, &nodes, &module_available, rah_res, warnings)
    }

    fn make_node(
        &self,
        id: NodeId,
        type_id: u32,
        state: ModuleState,
        mutaplasmid: Option<&BTreeMap<u32, f64>>,
        paired_node: Option<NodeId>,
    ) -> ItemNode {
        let rec = &self.sde.numeric.types[&type_id];
        let mut base_attrs = HashMap::new();
        base_attrs.insert(attrs::MASS, rec.mass);
        base_attrs.insert(attrs::CAPACITY, rec.capacity);

        if let Some(td) = self.sde.numeric.type_dogma.get(&type_id) {
            for &(aid, val) in &td.attributes {
                base_attrs.insert(aid, val);
            }
        }

        if let Some(overrides) = mutaplasmid {
            for (&aid, &val) in overrides {
                base_attrs.insert(aid, val);
            }
        }

        let mut required_skills = Vec::new();
        for skill_attr in [
            attrs::REQUIRED_SKILL_1,
            attrs::REQUIRED_SKILL_2,
            attrs::REQUIRED_SKILL_3,
            attrs::REQUIRED_SKILL_4,
            attrs::REQUIRED_SKILL_5,
            attrs::REQUIRED_SKILL_6,
        ] {
            if let Some(&sid) = base_attrs.get(&skill_attr) {
                let sid_u32 = sid as u32;
                if sid_u32 > 0 && !required_skills.contains(&sid_u32) {
                    required_skills.push(sid_u32);
                }
            }
        }
        if base_attrs
            .get(&attrs::REQUIRED_THERMO_DYNAMICS_SKILL)
            .copied()
            .unwrap_or(0.0)
            > 0.0
            && !required_skills.contains(&attrs::THERMODYNAMICS_SKILL_ID)
        {
            required_skills.push(attrs::THERMODYNAMICS_SKILL_ID);
        }

        ItemNode {
            id,
            type_id,
            group_id: rec.group_id,
            category_id: rec.category_id,
            state,
            attrs: base_attrs.clone(),
            base_attrs,
            required_skills,
            paired_node,
            frozen: false,
        }
    }

    fn effect_is_active_for_state(effect_id: u32, effect_category: u32, state: ModuleState) -> bool {
        if effect_id == effects::SKILL_EFFECT {
            return false;
        }
        if effect_id == effects::ONLINE {
            return state.is_online_or_higher();
        }
        match state {
            ModuleState::Offline => false,
            ModuleState::Online => matches!(
                effect_category,
                effects::CAT_PASSIVE | effects::CAT_ONLINE | effects::CAT_SYSTEM
            ),
            ModuleState::Active => matches!(
                effect_category,
                effects::CAT_PASSIVE
                    | effects::CAT_ONLINE
                    | effects::CAT_SYSTEM
                    | effects::CAT_ACTIVE
                    | effects::CAT_TARGET
                    | effects::CAT_AREA
            ),
            ModuleState::Overheated => matches!(
                effect_category,
                effects::CAT_PASSIVE
                    | effects::CAT_ONLINE
                    | effects::CAT_SYSTEM
                    | effects::CAT_ACTIVE
                    | effects::CAT_TARGET
                    | effects::CAT_AREA
                    | effects::CAT_OVERLOAD
            ),
        }
    }

    fn collect_modifiers(&self, nodes: &HashMap<NodeId, ItemNode>) -> Vec<PendingModifier> {
        let mut pending = Vec::new();
        // Command bursts do not stack in EVE Online: for each warfareBuffID, only the
        // strongest magnitude (`abs(val)`) across all active command bursts/command fits applies.
        let mut best_command_buffs: HashMap<u32, f64> = HashMap::new();

        for source in nodes.values() {
            if source.state == ModuleState::Offline {
                continue;
            }
            let Some(td) = self.sde.numeric.type_dogma.get(&source.type_id) else {
                continue;
            };

            let stacking_exempt =
                categories::STACKING_EXEMPT_CATEGORIES.contains(&source.category_id);

            let is_skill = source.category_id == categories::SKILL;
            let skill_level_mult = if is_skill {
                source.attr(&self.sde, attrs::SKILL_LEVEL)
            } else {
                1.0
            };

            if is_skill && skill_level_mult <= 0.0 {
                continue;
            }

            // Real CCP SDE skills include their own `ItemModifier(Item, modifying=skillLevel, PreMul)`
            // effect (e.g. effect 368). Only apply fallback `* skill_level_mult` when a skill has
            // no native self-scaling modifier (such as our synthetic unit-test SDE).
            let skill_has_native_scaling = is_skill
                && td.effects.iter().any(|&(eid, _)| {
                    eid != effects::SKILL_EFFECT
                        && self
                            .sde
                            .numeric
                            .dogma_effects
                            .get(&eid)
                            .map(|e| {
                                e.modifiers.iter().any(|m| {
                                    m.domain == ModifierDomain::Item
                                        && m.func == ModifierFunc::ItemModifier
                                        && m.modifying_attribute_id == attrs::SKILL_LEVEL
                                })
                            })
                            .unwrap_or(false)
                });

            // Real CCP SDE `moduleBonusMicrowarpdrive` / `moduleBonusAfterburner` effects hardcode
            // massAddition (796) and signatureRadiusBonus (554) in the game engine instead of
            // serializing them in `dogmaEffects.modifierInfo`. Synthesize them here in strict EVE
            // modifier order (ModAdd mass before PostPercent mass mods; PostPercent sig radius
            // after Pass 2 applies ship/skill MWD sig bloom reduction bonuses), while avoiding
            // double-application if an SDE effect already declares them (e.g. synthetic test SDE).
            if matches!(source.id, NodeId::Module(_)) && source.state.is_active_or_higher() {
                const SPEED_BOOST_FACTOR: u32 = 567;
                let sf = source.attr(&self.sde, attrs::SPEED_FACTOR);
                let sbf = source.attr(&self.sde, SPEED_BOOST_FACTOR);
                if sf > 0.0 && sbf > 0.0 {
                    let has_active_mod_for = |target_attr: u32| -> bool {
                        td.effects.iter().any(|&(eid, _)| {
                            self.sde
                                .numeric
                                .dogma_effects
                                .get(&eid)
                                .map(|eff| {
                                    Self::effect_is_active_for_state(
                                        eid,
                                        eff.effect_category,
                                        source.state,
                                    ) && eff
                                        .modifiers
                                        .iter()
                                        .any(|m| m.modified_attribute_id == target_attr)
                                })
                                .unwrap_or(false)
                        })
                    };

                    if !has_active_mod_for(attrs::MASS) {
                        let mass_add = source.attr(&self.sde, attrs::MASS_ADDITION);
                        if mass_add.abs() > 1e-9 {
                            pending.push(PendingModifier {
                                target: NodeId::Ship,
                                modified_attr: attrs::MASS,
                                op: ModifierOp::ModAdd,
                                value: mass_add,
                                stacking_exempt: true,
                            });
                        }
                    }

                    if !has_active_mod_for(attrs::SIGNATURE_RADIUS) {
                        let sig_bonus = source.attr(&self.sde, attrs::SIGNATURE_RADIUS_BONUS);
                        if sig_bonus.abs() > 1e-9 {
                            pending.push(PendingModifier {
                                target: NodeId::Ship,
                                modified_attr: attrs::SIGNATURE_RADIUS,
                                op: ModifierOp::PostPercent,
                                value: sig_bonus,
                                stacking_exempt: true,
                            });
                        }
                    }
                }
            }

            for &(effect_id, _) in &td.effects {
                let Some(effect) = self.sde.numeric.dogma_effects.get(&effect_id) else {
                    continue;
                };
                if !Self::effect_is_active_for_state(effect_id, effect.effect_category, source.state)
                {
                    continue;
                }

                if effect.modifiers.is_empty() {
                    // CCP hardcodes T3 subsystem slot/hardpoint modifiers in the game engine
                    // rather than serializing them in dogmaEffects.modifierInfo.
                    if effect_id == effects::SLOT_MODIFIER {
                        for (src_attr, dst_attr) in [
                            (attrs::HI_SLOT_MODIFIER, attrs::HI_SLOTS),
                            (attrs::MED_SLOT_MODIFIER, attrs::MED_SLOTS),
                            (attrs::LOW_SLOT_MODIFIER, attrs::LOW_SLOTS),
                        ] {
                            let v = source.attr(&self.sde, src_attr);
                            if v.abs() > 1e-9 {
                                pending.push(PendingModifier {
                                    target: NodeId::Ship,
                                    modified_attr: dst_attr,
                                    op: ModifierOp::ModAdd,
                                    value: v,
                                    stacking_exempt: true,
                                });
                            }
                        }
                        continue;
                    }
                    if effect_id == effects::HARDPOINT_MODIFIER_EFFECT {
                        for (src_attr, dst_attr) in [
                            (attrs::TURRET_HARDPOINT_MODIFIER, attrs::TURRET_SLOTS_LEFT),
                            (attrs::LAUNCHER_HARDPOINT_MODIFIER, attrs::LAUNCHER_SLOTS_LEFT),
                        ] {
                            let v = source.attr(&self.sde, src_attr);
                            if v.abs() > 1e-9 {
                                pending.push(PendingModifier {
                                    target: NodeId::Ship,
                                    modified_attr: dst_attr,
                                    op: ModifierOp::ModAdd,
                                    value: v,
                                    stacking_exempt: true,
                                });
                            }
                        }
                        continue;
                    }
                    if matches!(source.id, NodeId::Projected(_, _))
                        && effect.effect_category == effects::CAT_TARGET
                    {
                        let sf = source.attr(&self.sde, attrs::SPEED_FACTOR);
                        if sf < 0.0 {
                            pending.push(PendingModifier {
                                target: NodeId::Ship,
                                modified_attr: attrs::MAX_VELOCITY,
                                op: ModifierOp::PostPercent,
                                value: sf,
                                stacking_exempt: false,
                            });
                        }
                        let sig = source.attr(&self.sde, attrs::SIGNATURE_RADIUS_BONUS);
                        if sig.abs() > 1e-9 {
                            pending.push(PendingModifier {
                                target: NodeId::Ship,
                                modified_attr: attrs::SIGNATURE_RADIUS,
                                op: ModifierOp::PostPercent,
                                value: sig,
                                stacking_exempt: false,
                            });
                        }
                        continue;
                    }
                    // CCP hardcodes several skill bonus effects in the game server rather than
                    // serializing them in `dogmaEffects.modifierInfo`:
                    // - 660/661/662/668: Missile skill EM/Exp/Kin/Therm damage % bonus
                    // - 1730: Drone Operation / Drone Specialization damage % bonus
                    // - 1851: Missile Specialization ROF % bonus (`selfRof`)
                    // - 848: Cloaking skill targeting delay % bonus
                    if is_skill {
                        let skill_bonus = |attr_id: u32| -> f64 {
                            let mut v = source.attr(&self.sde, attr_id);
                            if !skill_has_native_scaling {
                                v *= skill_level_mult;
                            }
                            v
                        };
                        match effect_id {
                            660 | 661 | 662 | 668 => {
                                let dst_attr = match effect_id {
                                    660 => attrs::EM_DAMAGE,
                                    661 => attrs::EXPLOSIVE_DAMAGE,
                                    662 => attrs::KINETIC_DAMAGE,
                                    _ => attrs::THERMAL_DAMAGE,
                                };
                                let val = skill_bonus(attrs::DAMAGE_MULTIPLIER_BONUS);
                                if val.abs() > 1e-9 {
                                    for target in self.resolve_modifier_targets(
                                        source,
                                        ModifierDomain::Char,
                                        ModifierFunc::OwnerRequiredSkillModifier,
                                        None,
                                        Some(source.type_id),
                                        nodes,
                                    ) {
                                        pending.push(PendingModifier {
                                            target,
                                            modified_attr: dst_attr,
                                            op: ModifierOp::PostPercent,
                                            value: val,
                                            stacking_exempt: true,
                                        });
                                    }
                                }
                                continue;
                            }
                            1730 => {
                                let val = skill_bonus(attrs::DAMAGE_MULTIPLIER_BONUS);
                                if val.abs() > 1e-9 {
                                    for target in self.resolve_modifier_targets(
                                        source,
                                        ModifierDomain::Char,
                                        ModifierFunc::OwnerRequiredSkillModifier,
                                        None,
                                        Some(source.type_id),
                                        nodes,
                                    ) {
                                        pending.push(PendingModifier {
                                            target,
                                            modified_attr: attrs::DAMAGE_MULTIPLIER,
                                            op: ModifierOp::PostPercent,
                                            value: val,
                                            stacking_exempt: true,
                                        });
                                    }
                                }
                                continue;
                            }
                            1851 => {
                                let val = skill_bonus(attrs::ROF_BONUS);
                                if val.abs() > 1e-9 {
                                    for target in self.resolve_modifier_targets(
                                        source,
                                        ModifierDomain::Ship,
                                        ModifierFunc::LocationRequiredSkillModifier,
                                        None,
                                        Some(source.type_id),
                                        nodes,
                                    ) {
                                        pending.push(PendingModifier {
                                            target,
                                            modified_attr: attrs::SPEED,
                                            op: ModifierOp::PostPercent,
                                            value: val,
                                            stacking_exempt: true,
                                        });
                                    }
                                }
                                continue;
                            }
                            848 => {
                                let val = skill_bonus(attrs::CLOAKING_TARGETING_DELAY_BONUS);
                                if val.abs() > 1e-9 {
                                    for target in self.resolve_modifier_targets(
                                        source,
                                        ModifierDomain::Ship,
                                        ModifierFunc::LocationRequiredSkillModifier,
                                        None,
                                        Some(source.type_id),
                                        nodes,
                                    ) {
                                        pending.push(PendingModifier {
                                            target,
                                            modified_attr: attrs::CLOAKING_TARGETING_DELAY,
                                            op: ModifierOp::PostPercent,
                                            value: val,
                                            stacking_exempt: true,
                                        });
                                    }
                                }
                                continue;
                            }
                            _ => {}
                        }
                    }
                }

                for m in &effect.modifiers {
                    let mut mod_val = source.attr(&self.sde, m.modifying_attribute_id);
                    if is_skill
                        && !skill_has_native_scaling
                        && m.modifying_attribute_id != attrs::SKILL_LEVEL
                    {
                        mod_val *= skill_level_mult;
                    }

                    // Determine target nodes based on domain + func
                    let targets = self.resolve_modifier_targets(
                        source,
                        m.domain,
                        m.func,
                        m.group_id,
                        m.skill_type_id,
                        nodes,
                    );
                    for target in targets {
                        pending.push(PendingModifier {
                            target,
                            modified_attr: m.modified_attribute_id,
                            op: m.operation,
                            value: mod_val,
                            stacking_exempt,
                        });
                    }
                }
            }

            // Collect strongest warfareBuff1..4 values across all active Command Bursts
            if matches!(source.id, NodeId::CommandBurst(_)) {
                for (id_attr, val_attr) in [
                    (attrs::WARFARE_BUFF_1_ID, attrs::WARFARE_BUFF_1_VALUE),
                    (attrs::WARFARE_BUFF_2_ID, attrs::WARFARE_BUFF_2_VALUE),
                    (attrs::WARFARE_BUFF_3_ID, attrs::WARFARE_BUFF_3_VALUE),
                    (attrs::WARFARE_BUFF_4_ID, attrs::WARFARE_BUFF_4_VALUE),
                ] {
                    let buff_id = source.attr(&self.sde, id_attr).round() as u32;
                    let buff_val = source.attr(&self.sde, val_attr);
                    if buff_id == 0 || buff_val.abs() <= 1e-9 {
                        continue;
                    }
                    best_command_buffs
                        .entry(buff_id)
                        .and_modify(|existing| {
                            if buff_val.abs() > existing.abs() {
                                *existing = buff_val;
                            }
                        })
                        .or_insert(buff_val);
                }
            }
        }

        // Apply deduplicated Fleet Command Bursts onto our ship and modules (non-stacking)
        for (buff_id, buff_val) in best_command_buffs {
            let push_ship = |pending: &mut Vec<PendingModifier>, attr_id: u32, val: f64| {
                pending.push(PendingModifier {
                    target: NodeId::Ship,
                    modified_attr: attr_id,
                    op: ModifierOp::PostPercent,
                    value: val,
                    stacking_exempt: true,
                });
            };
            match buff_id {
                10 => {
                    // Shield Harmonizing (Shield Resists)
                    for a in [
                        attrs::SHIELD_EM_DAMAGE_RESONANCE,
                        attrs::SHIELD_THERMAL_DAMAGE_RESONANCE,
                        attrs::SHIELD_KINETIC_DAMAGE_RESONANCE,
                        attrs::SHIELD_EXPLOSIVE_DAMAGE_RESONANCE,
                    ] {
                        push_ship(&mut pending, a, buff_val);
                    }
                }
                11 => {
                    // Active Shielding (Shield Booster duration & cap)
                    for n in nodes.values().filter(|n| {
                        matches!(n.id, NodeId::Module(_))
                            && n.attr(&self.sde, attrs::SHIELD_BONUS) > 0.0
                    }) {
                        pending.push(PendingModifier {
                            target: n.id,
                            modified_attr: attrs::DURATION,
                            op: ModifierOp::PostPercent,
                            value: buff_val,
                            stacking_exempt: true,
                        });
                        pending.push(PendingModifier {
                            target: n.id,
                            modified_attr: attrs::CAPACITOR_NEED,
                            op: ModifierOp::PostPercent,
                            value: buff_val,
                            stacking_exempt: true,
                        });
                    }
                }
                12 => push_ship(&mut pending, attrs::SHIELD_CAPACITY, buff_val), // Shield Extension
                13 => {
                    // Armor Energizing (Armor Resists)
                    for a in [
                        attrs::ARMOR_EM_DAMAGE_RESONANCE,
                        attrs::ARMOR_THERMAL_DAMAGE_RESONANCE,
                        attrs::ARMOR_KINETIC_DAMAGE_RESONANCE,
                        attrs::ARMOR_EXPLOSIVE_DAMAGE_RESONANCE,
                    ] {
                        push_ship(&mut pending, a, buff_val);
                    }
                }
                14 => {
                    // Rapid Repair (Armor Rep duration & cap)
                    for n in nodes.values().filter(|n| {
                        matches!(n.id, NodeId::Module(_))
                            && n.attr(&self.sde, attrs::ARMOR_DAMAGE_AMOUNT) > 0.0
                    }) {
                        pending.push(PendingModifier {
                            target: n.id,
                            modified_attr: attrs::DURATION,
                            op: ModifierOp::PostPercent,
                            value: buff_val,
                            stacking_exempt: true,
                        });
                        pending.push(PendingModifier {
                            target: n.id,
                            modified_attr: attrs::CAPACITOR_NEED,
                            op: ModifierOp::PostPercent,
                            value: buff_val,
                            stacking_exempt: true,
                        });
                    }
                }
                15 => push_ship(&mut pending, attrs::ARMOR_HP, buff_val), // Armor Reinforcement
                16 => push_ship(&mut pending, attrs::SCAN_RESOLUTION, buff_val), // Sensor Opt
                18 => {
                    // Electronic Hardening (Sensor Strength)
                    for a in [
                        attrs::SCAN_RADAR_STRENGTH,
                        attrs::SCAN_LADAR_STRENGTH,
                        attrs::SCAN_MAGNETOMETRIC_STRENGTH,
                        attrs::SCAN_GRAVIMETRIC_STRENGTH,
                    ] {
                        push_ship(&mut pending, a, buff_val);
                    }
                }
                20 => push_ship(&mut pending, attrs::SIGNATURE_RADIUS, buff_val), // Evasive
                22 => {
                    // Rapid Deployment (Propulsion Speed Factor)
                    for n in nodes.values().filter(|n| {
                        matches!(n.id, NodeId::Module(_)) && n.group_id == 46
                    }) {
                        pending.push(PendingModifier {
                            target: n.id,
                            modified_attr: attrs::SPEED_FACTOR,
                            op: ModifierOp::PostPercent,
                            value: buff_val,
                            stacking_exempt: true,
                        });
                    }
                }
                26 => push_ship(&mut pending, attrs::MAX_TARGET_RANGE, buff_val), // Sensor Opt Range
                60 => push_ship(&mut pending, attrs::AGILITY, buff_val),          // Evasive Agility
                _ => {}
            }
        }

        pending
    }

    fn resolve_modifier_targets(
        &self,
        source: &ItemNode,
        domain: ModifierDomain,
        func: ModifierFunc,
        group_id: Option<u32>,
        skill_type_id: Option<u32>,
        nodes: &HashMap<NodeId, ItemNode>,
    ) -> Vec<NodeId> {
        let is_external = matches!(
            source.id,
            NodeId::Projected(_, _)
                | NodeId::ProjectedCharge(_, _)
                | NodeId::CommandBurst(_)
                | NodeId::CommandCharge(_)
        );
        if is_external {
            // External projected/command sources only modify themselves/paired charge (Item/Other)
            // when not frozen, or our ship/modules via ModifierDomain::Target (for Projected modules).
            return match domain {
                ModifierDomain::Item if !source.frozen => vec![source.id],
                ModifierDomain::Other if !source.frozen => {
                    source.paired_node.into_iter().collect()
                }
                ModifierDomain::Target if matches!(source.id, NodeId::Projected(_, _)) => {
                    match func {
                        ModifierFunc::ItemModifier => vec![NodeId::Ship],
                        ModifierFunc::LocationModifier => nodes
                            .values()
                            .filter(|n| matches!(n.id, NodeId::Module(_) | NodeId::Charge(_)))
                            .map(|n| n.id)
                            .collect(),
                        ModifierFunc::LocationGroupModifier => group_id
                            .map(|gid| {
                                nodes
                                    .values()
                                    .filter(|n| {
                                        matches!(n.id, NodeId::Module(_) | NodeId::Charge(_))
                                            && n.group_id == gid
                                    })
                                    .map(|n| n.id)
                                    .collect()
                            })
                            .unwrap_or_default(),
                        ModifierFunc::LocationRequiredSkillModifier => skill_type_id
                            .map(|sid| {
                                nodes
                                    .values()
                                    .filter(|n| {
                                        matches!(n.id, NodeId::Module(_) | NodeId::Charge(_))
                                            && n.required_skills.contains(&sid)
                                    })
                                    .map(|n| n.id)
                                    .collect()
                            })
                            .unwrap_or_default(),
                        ModifierFunc::OwnerRequiredSkillModifier => Vec::new(),
                    }
                }
                _ => Vec::new(),
            };
        }

        match func {
            ModifierFunc::ItemModifier => match domain {
                ModifierDomain::Item => vec![source.id],
                ModifierDomain::Ship => vec![NodeId::Ship],
                ModifierDomain::Char => vec![NodeId::Char],
                ModifierDomain::Other => source.paired_node.into_iter().collect(),
                ModifierDomain::Target | ModifierDomain::Structure => Vec::new(),
            },
            ModifierFunc::LocationModifier => match domain {
                ModifierDomain::Ship => nodes
                    .values()
                    .filter(|n| matches!(n.id, NodeId::Module(_) | NodeId::Charge(_)))
                    .map(|n| n.id)
                    .collect(),
                ModifierDomain::Char => nodes
                    .values()
                    .filter(|n| {
                        matches!(
                            n.id,
                            NodeId::Ship
                                | NodeId::Drone(_)
                                | NodeId::Implant(_)
                                | NodeId::Booster(_)
                        )
                    })
                    .map(|n| n.id)
                    .collect(),
                _ => Vec::new(),
            },
            ModifierFunc::LocationGroupModifier => {
                let Some(gid) = group_id else {
                    return Vec::new();
                };
                match domain {
                    ModifierDomain::Ship => nodes
                        .values()
                        .filter(|n| {
                            matches!(n.id, NodeId::Module(_) | NodeId::Charge(_))
                                && n.group_id == gid
                        })
                        .map(|n| n.id)
                        .collect(),
                    ModifierDomain::Char => nodes
                        .values()
                        .filter(|n| {
                            matches!(
                                n.id,
                                NodeId::Ship
                                    | NodeId::Drone(_)
                                    | NodeId::Implant(_)
                                    | NodeId::Booster(_)
                            ) && n.group_id == gid
                        })
                        .map(|n| n.id)
                        .collect(),
                    _ => Vec::new(),
                }
            }
            ModifierFunc::LocationRequiredSkillModifier => {
                let Some(sid) = skill_type_id else {
                    return Vec::new();
                };
                match domain {
                    ModifierDomain::Ship => nodes
                        .values()
                        .filter(|n| {
                            matches!(n.id, NodeId::Module(_) | NodeId::Charge(_))
                                && n.required_skills.contains(&sid)
                        })
                        .map(|n| n.id)
                        .collect(),
                    ModifierDomain::Char => nodes
                        .values()
                        .filter(|n| {
                            matches!(
                                n.id,
                                NodeId::Ship
                                    | NodeId::Drone(_)
                                    | NodeId::Implant(_)
                                    | NodeId::Booster(_)
                            ) && n.required_skills.contains(&sid)
                        })
                        .map(|n| n.id)
                        .collect(),
                    _ => Vec::new(),
                }
            }
            ModifierFunc::OwnerRequiredSkillModifier => {
                let Some(sid) = skill_type_id else {
                    return Vec::new();
                };
                nodes
                    .values()
                    .filter(|n| {
                        matches!(
                            n.id,
                            NodeId::Ship
                                | NodeId::Module(_)
                                | NodeId::Charge(_)
                                | NodeId::Drone(_)
                                | NodeId::Implant(_)
                                | NodeId::Booster(_)
                        ) && n.required_skills.contains(&sid)
                    })
                    .map(|n| n.id)
                    .collect()
            }
        }
    }

    fn apply_modifiers(&self, nodes: &mut HashMap<NodeId, ItemNode>, pending: Vec<PendingModifier>) {
        // Group modifiers by (target NodeId, modified_attr)
        let mut grouped: HashMap<(NodeId, u32), Vec<PendingModifier>> = HashMap::new();
        for m in pending {
            grouped.entry((m.target, m.modified_attr)).or_default().push(m);
        }

        for ((target_id, attr_id), mods) in grouped {
            let Some(node) = nodes.get(&target_id) else {
                continue;
            };
            let mut val = node.attr(&self.sde, attr_id);
            let attr_meta = self.sde.numeric.dogma_attributes.get(&attr_id);
            let stackable = attr_meta.map(|a| a.stackable).unwrap_or(true);
            let high_is_good = attr_meta.map(|a| a.high_is_good).unwrap_or(true);

            // In CCP's Dogma engine (and eos/Pyfa), each multiplicative operator
            // (`PreMul`, `PreDiv`, `PostMul`, `PostDiv`, `PostPercent`) has its own
            // independent stacking penalty bucket. Thus Siege (`PostPercent`) does not
            // penalize Gyrostabilizers (`PostMul`), Bastion ROF (`PostPercent`) does not
            // penalize Heat Sinks (`PostMul`), and Damage Control (`PreMul`) does not
            // penalize Hardeners/Shield Amplifiers/Membranes/Rigs (`PostPercent`).
            let apply_mul_bucket = |val: &mut f64, items: Vec<(f64, bool)>| {
                let mut exempt_factors = Vec::new();
                let mut penalized_pos = Vec::new(); // factor > 1.0
                let mut penalized_neg = Vec::new(); // factor < 1.0

                for (factor, is_exempt) in items {
                    if (factor - 1.0).abs() < 1e-12 {
                        continue;
                    }
                    if stackable || is_exempt {
                        exempt_factors.push(factor);
                    } else if factor > 1.0 {
                        penalized_pos.push(factor);
                    } else {
                        penalized_neg.push(factor);
                    }
                }

                for f in exempt_factors {
                    *val *= f;
                }

                // Sort positive factors descending (strongest bonus first)
                penalized_pos
                    .sort_by(|a, b| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));
                for (n, f) in penalized_pos.into_iter().enumerate() {
                    let eff = (-((n as f64) / STACKING_CONSTANT).powi(2)).exp();
                    *val *= 1.0 + (f - 1.0) * eff;
                }

                // Sort negative factors ascending (strongest reduction / lowest factor first)
                penalized_neg
                    .sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                for (n, f) in penalized_neg.into_iter().enumerate() {
                    let eff = (-((n as f64) / STACKING_CONSTANT).powi(2)).exp();
                    *val *= 1.0 + (f - 1.0) * eff;
                }
            };

            let pick_assign = |op: ModifierOp| -> Option<f64> {
                let mut best: Option<f64> = None;
                for m in mods.iter().filter(|m| m.op == op) {
                    best = Some(match best {
                        None => m.value,
                        Some(cur) => {
                            if high_is_good {
                                cur.max(m.value)
                            } else {
                                cur.min(m.value)
                            }
                        }
                    });
                }
                best
            };

            // Strict EVE Dogma operation order with independent per-operator stacking buckets:
            // 1. PreAssign
            if let Some(v) = pick_assign(ModifierOp::PreAssign) {
                val = v;
            }
            // 2. PreMul
            let pre_mul: Vec<(f64, bool)> = mods
                .iter()
                .filter(|m| m.op == ModifierOp::PreMul)
                .map(|m| (m.value, m.stacking_exempt))
                .collect();
            apply_mul_bucket(&mut val, pre_mul);
            // 3. PreDiv
            let pre_div: Vec<(f64, bool)> = mods
                .iter()
                .filter(|m| m.op == ModifierOp::PreDiv && m.value.abs() > 1e-12)
                .map(|m| (1.0 / m.value, m.stacking_exempt))
                .collect();
            apply_mul_bucket(&mut val, pre_div);
            // 4. ModAdd
            for m in mods.iter().filter(|m| m.op == ModifierOp::ModAdd) {
                val += m.value;
            }
            // 5. ModSub
            for m in mods.iter().filter(|m| m.op == ModifierOp::ModSub) {
                val -= m.value;
            }
            // 6. PostMul
            let post_mul: Vec<(f64, bool)> = mods
                .iter()
                .filter(|m| m.op == ModifierOp::PostMul)
                .map(|m| (m.value, m.stacking_exempt))
                .collect();
            apply_mul_bucket(&mut val, post_mul);
            // 7. PostDiv
            let post_div: Vec<(f64, bool)> = mods
                .iter()
                .filter(|m| m.op == ModifierOp::PostDiv && m.value.abs() > 1e-12)
                .map(|m| (1.0 / m.value, m.stacking_exempt))
                .collect();
            apply_mul_bucket(&mut val, post_div);
            // 8. PostPercent
            let post_percent: Vec<(f64, bool)> = mods
                .iter()
                .filter(|m| m.op == ModifierOp::PostPercent)
                .map(|m| (1.0 + m.value / 100.0, m.stacking_exempt))
                .collect();
            apply_mul_bucket(&mut val, post_percent);
            // 9. PostAssign
            if let Some(v) = pick_assign(ModifierOp::PostAssign) {
                val = v;
            }

            if let Some(node_mut) = nodes.get_mut(&target_id) {
                node_mut.attrs.insert(attr_id, val);
            }
        }
    }

    fn apply_propulsion_modules(&self, nodes: &mut HashMap<NodeId, ItemNode>) {
        // EVE AB / MWD velocity formula (massAddition and signatureRadiusBonus are already
        // applied in exact Dogma order during `collect_modifiers`):
        // maxVelocity *= 1 + (speedFactor / 100) * (speedBoostFactor / ship_mass).
        const SPEED_BOOST_FACTOR: u32 = 567;
        let mut prop_boosts: Vec<(f64, f64)> = Vec::new();

        for node in nodes.values() {
            if !matches!(node.id, NodeId::Module(_)) || !node.state.is_active_or_higher() {
                continue;
            }
            let sf = node.attr(&self.sde, attrs::SPEED_FACTOR);
            let sbf = node.attr(&self.sde, SPEED_BOOST_FACTOR);
            if sf > 0.0 && sbf > 0.0 {
                prop_boosts.push((sf, sbf));
            }
        }

        if prop_boosts.is_empty() {
            return;
        }

        if let Some(ship) = nodes.get_mut(&NodeId::Ship) {
            let ship_mass = ship.attr(&self.sde, attrs::MASS);
            if ship_mass > 0.0 {
                let mut vel = ship.attr(&self.sde, attrs::MAX_VELOCITY);
                for (sf, sbf) in prop_boosts {
                    vel *= 1.0 + (sf / 100.0) * (sbf / ship_mass);
                }
                ship.attrs.insert(attrs::MAX_VELOCITY, vel);
            }
        }
    }

    fn apply_reactive_armor_hardener(
        &self,
        nodes: &mut HashMap<NodeId, ItemNode>,
        fit: &FitState,
    ) -> Option<[f64; 4]> {
        let mut rah_info: Option<(usize, f64)> = None;
        for (idx, _m) in fit.modules.iter().enumerate() {
            let Some(node) = nodes.get(&NodeId::Module(idx)) else {
                continue;
            };
            if !node.state.is_active_or_higher() {
                continue;
            }
            if node.group_id == groups::REACTIVE_ARMOR_HARDENER
                || self.sde.has_effect(node.type_id, effects::ADAPTIVE_ARMOR_HARDENER)
            {
                let shift = node.attr(&self.sde, attrs::RESISTANCE_SHIFT_AMOUNT);
                let step = if shift > 0.0 { shift / 100.0 } else { 0.06 };
                rah_info = Some((idx, step));
                break;
            }
        }
        let Some((rah_idx, shift_step)) = rah_info else {
            return None;
        };

        let rah_mod = &fit.modules[rah_idx];
        let mut rah_res = if rah_mod.rah_auto_adapt {
            // Opt-in iterative convergence against incoming damage profile
            let dmg = fit.damage_profile.normalized();
            let mut r = [0.15_f64; 4]; // EM, Therm, Kin, Exp
            let ship_base_res = {
                let ship = &nodes[&NodeId::Ship];
                [
                    ship.attr(&self.sde, attrs::ARMOR_EM_DAMAGE_RESONANCE),
                    ship.attr(&self.sde, attrs::ARMOR_THERMAL_DAMAGE_RESONANCE),
                    ship.attr(&self.sde, attrs::ARMOR_KINETIC_DAMAGE_RESONANCE),
                    ship.attr(&self.sde, attrs::ARMOR_EXPLOSIVE_DAMAGE_RESONANCE),
                ]
            };

            for _ in 0..40 {
                let mut taken = [0.0_f64; 4];
                for i in 0..4 {
                    taken[i] = dmg[i] * ship_base_res[i] * (1.0 - r[i]);
                }
                let max_taken = taken.iter().copied().fold(0.0_f64, f64::max);
                if max_taken <= 1e-9 {
                    break;
                }
                let avg = taken.iter().sum::<f64>() / 4.0;
                let mut pool = 0.0;
                let mut gainers = Vec::new();
                for i in 0..4 {
                    if taken[i] < avg - 1e-6 && r[i] > 0.0 {
                        let take = r[i].min(shift_step * 0.5);
                        r[i] -= take;
                        pool += take;
                    } else if taken[i] > avg + 1e-6 {
                        gainers.push(i);
                    }
                }
                if gainers.is_empty() || pool <= 1e-9 {
                    break;
                }
                let share = pool / gainers.len() as f64;
                for i in gainers {
                    r[i] = (r[i] + share).min(0.60);
                }
            }
            r
        } else {
            // Manual or default unshifted 15/15/15/15 split — independent of Defense damage profile
            let mut r = rah_mod.rah_resists.unwrap_or([0.15, 0.15, 0.15, 0.15]);
            for v in &mut r {
                *v = v.clamp(0.0, 0.60);
            }
            let sum: f64 = r.iter().sum();
            if sum > 0.60 + 1e-6 {
                let scale = 0.60 / sum;
                for v in &mut r {
                    *v *= scale;
                }
            }
            r
        };

        // Clamp clean floating point bounds
        for v in &mut rah_res {
            *v = v.clamp(0.0, 0.60);
        }

        // Apply RAH resonances to Ship armor resonances (non-stacking-penalized in EVE)
        if let Some(ship) = nodes.get_mut(&NodeId::Ship) {
            let attr_ids = [
                attrs::ARMOR_EM_DAMAGE_RESONANCE,
                attrs::ARMOR_THERMAL_DAMAGE_RESONANCE,
                attrs::ARMOR_KINETIC_DAMAGE_RESONANCE,
                attrs::ARMOR_EXPLOSIVE_DAMAGE_RESONANCE,
            ];
            for i in 0..4 {
                let current = ship.attr(&self.sde, attr_ids[i]);
                ship.attrs.insert(attr_ids[i], current * (1.0 - rah_res[i]));
            }
        }
        Some(rah_res)
    }

    fn collect_ship_stats(
        &self,
        fit: &FitState,
        nodes: &HashMap<NodeId, ItemNode>,
        module_available: &[bool],
        rah_res: Option<[f64; 4]>,
        mut warnings: Vec<FitWarning>,
    ) -> (ShipStats, FitCombatProfile) {
        let ship = &nodes[&NodeId::Ship];
        let char_node = &nodes[&NodeId::Char];

        // Strategic Cruisers still carry legacy maxSubSystems=5 in CCP's SDE even though
        // modern EVE Online has exactly 4 subsystem slots (Core, Defensive, Offensive, Propulsion).
        let raw_subsystems = ship
            .attr(&self.sde, attrs::MAX_SUBSYSTEMS)
            .round()
            .max(0.0) as u32;
        let subsystem_slots_total = if ship.group_id == groups::STRATEGIC_CRUISER {
            raw_subsystems.min(4)
        } else {
            raw_subsystems
        };

        // --- Fitting Resources ---
        let mut fitting = FittingResources {
            cpu_output: ship.attr(&self.sde, attrs::CPU_OUTPUT),
            power_output: ship.attr(&self.sde, attrs::POWER_OUTPUT),
            calibration_output: ship.attr(&self.sde, attrs::UPGRADE_CAPACITY),
            high_slots_total: ship.attr(&self.sde, attrs::HI_SLOTS).round().max(0.0) as u32,
            mid_slots_total: ship.attr(&self.sde, attrs::MED_SLOTS).round().max(0.0) as u32,
            low_slots_total: ship.attr(&self.sde, attrs::LOW_SLOTS).round().max(0.0) as u32,
            rig_slots_total: ship.attr(&self.sde, attrs::RIG_SLOTS).round().max(0.0) as u32,
            subsystem_slots_total,
            turret_hardpoints_total: ship
                .attr(&self.sde, attrs::TURRET_SLOTS_LEFT)
                .round()
                .max(0.0) as u32,
            launcher_hardpoints_total: ship
                .attr(&self.sde, attrs::LAUNCHER_SLOTS_LEFT)
                .round()
                .max(0.0) as u32,
            ..Default::default()
        };

        let mut offense = OffenseStats::default();
        let mut mining = MiningStats::default();
        let mut cap_consumers: Vec<CapConsumer> = Vec::new();
        let mut graph_weapons: Vec<WeaponProfile> = Vec::new();
        let mut graph_ewar: Vec<OffensiveEwar> = Vec::new();
        let mut max_weapon_range_m = 0.0_f64;
        let mut shield_boost_hps = 0.0;
        let mut armor_repair_hps = 0.0;
        let mut hull_repair_hps = 0.0;
        let mut module_stats = Vec::with_capacity(fit.modules.len());

        for (idx, m) in fit.modules.iter().enumerate() {
            if !module_available[idx] {
                module_stats.push(ModuleComputedStats {
                    module_index: idx,
                    type_id: m.type_id,
                    available: false,
                    ..Default::default()
                });
                continue;
            }
            let node = &nodes[&NodeId::Module(idx)];

            match m.slot {
                SlotType::High => fitting.high_slots_used += 1,
                SlotType::Mid => fitting.mid_slots_used += 1,
                SlotType::Low => fitting.low_slots_used += 1,
                SlotType::Rig => fitting.rig_slots_used += 1,
                SlotType::Subsystem => fitting.subsystem_slots_used += 1,
                _ => {}
            }

            let is_turret = self.sde.has_effect(m.type_id, effects::TURRET_FITTED);
            let is_launcher = self.sde.has_effect(m.type_id, effects::LAUNCHER_FITTED);
            if is_turret {
                fitting.turret_hardpoints_used += 1;
            }
            if is_launcher {
                fitting.launcher_hardpoints_used += 1;
            }

            let eff_state = node.state;

            let cpu = if eff_state.is_online_or_higher() {
                node.attr(&self.sde, attrs::CPU)
            } else {
                0.0
            };
            let power = if eff_state.is_online_or_higher() {
                node.attr(&self.sde, attrs::POWER)
            } else {
                0.0
            };
            let calibration = if m.slot == SlotType::Rig {
                node.attr(&self.sde, attrs::UPGRADE_COST)
            } else {
                0.0
            };

            fitting.cpu_used += cpu;
            fitting.power_used += power;
            fitting.calibration_used += calibration;

            // Cycle time: weapons use speed (51), other active modules use duration (73)
            let speed_ms = node.attr(&self.sde, attrs::SPEED);
            let duration_ms = node.attr(&self.sde, attrs::DURATION);
            let cycle_ms = if is_turret || is_launcher {
                if speed_ms > 0.0 {
                    speed_ms
                } else {
                    duration_ms
                }
            } else if duration_ms > 0.0 {
                duration_ms
            } else {
                speed_ms
            };
            let cycle_time_s = if cycle_ms > 0.0 {
                cycle_ms / 1000.0
            } else {
                0.0
            };

            let is_fueled_shield_booster =
                self.sde.has_effect(m.type_id, effects::FUELED_SHIELD_BOOSTING);
            let is_fueled_armor_repairer =
                self.sde.has_effect(m.type_id, effects::FUELED_ARMOR_REPAIR);
            let charge_node = nodes.get(&NodeId::Charge(idx));

            // Loaded Ancillary Shield Boosters run on Cap Booster charges instead of ship capacitor.
            let cap_need = if is_fueled_shield_booster && charge_node.is_some() {
                0.0
            } else {
                node.attr(&self.sde, attrs::CAPACITOR_NEED)
            };
            if eff_state.is_active_or_higher() && cycle_time_s > 0.0 && cap_need.abs() > 1e-6 {
                cap_consumers.push(CapConsumer::new(cap_need, cycle_time_s));
            }

            // Weapon DPS & Volley
            let mut mod_dps = 0.0;
            let mut mod_volley = 0.0;
            let mut mod_em_v = 0.0;
            let mut mod_therm_v = 0.0;
            let mut mod_kin_v = 0.0;
            let mut mod_exp_v = 0.0;
            let mut mod_baked_spool_mult = 1.0;
            let mut mod_spool_per_cycle = 0.0;
            let mut mod_spool_max = 0.0;
            if eff_state.is_active_or_higher() && (is_turret || is_launcher) && cycle_time_s > 0.0 {
                let (em, therm, kin, exp) = if let Some(cn) = charge_node {
                    (
                        cn.attr(&self.sde, attrs::EM_DAMAGE),
                        cn.attr(&self.sde, attrs::THERMAL_DAMAGE),
                        cn.attr(&self.sde, attrs::KINETIC_DAMAGE),
                        cn.attr(&self.sde, attrs::EXPLOSIVE_DAMAGE),
                    )
                } else {
                    (
                        node.attr(&self.sde, attrs::EM_DAMAGE),
                        node.attr(&self.sde, attrs::THERMAL_DAMAGE),
                        node.attr(&self.sde, attrs::KINETIC_DAMAGE),
                        node.attr(&self.sde, attrs::EXPLOSIVE_DAMAGE),
                    )
                };

                let mut dmg_mult = if is_turret {
                    let dm = node.attr(&self.sde, attrs::DAMAGE_MULTIPLIER);
                    if dm > 0.0 { dm } else { 1.0 }
                } else if is_launcher {
                    let mdm = nodes
                        .get(&NodeId::Char)
                        .map(|c| c.attr(&self.sde, attrs::MISSILE_DAMAGE_MULTIPLIER))
                        .unwrap_or(1.0);
                    if mdm > 0.0 { mdm } else { 1.0 }
                } else {
                    1.0
                };

                // Triglavian spool-up
                let spool_max = node.attr(&self.sde, attrs::DAMAGE_MULTIPLIER_BONUS_MAX);
                let spool_per_cycle = node.attr(&self.sde, attrs::DAMAGE_MULTIPLIER_BONUS_PER_CYCLE);
                if spool_max > 0.0 {
                    let factor = m.spool_factor.unwrap_or(0.0).clamp(0.0, 1.0);
                    let mult = 1.0 + factor * spool_max;
                    dmg_mult *= mult;
                    mod_baked_spool_mult = mult;
                    mod_spool_per_cycle = spool_per_cycle;
                    mod_spool_max = spool_max;
                }

                let em_v = em * dmg_mult;
                let therm_v = therm * dmg_mult;
                let kin_v = kin * dmg_mult;
                let exp_v = exp * dmg_mult;

                mod_em_v = em_v;
                mod_therm_v = therm_v;
                mod_kin_v = kin_v;
                mod_exp_v = exp_v;
                mod_volley = em_v + therm_v + kin_v + exp_v;
                mod_dps = mod_volley / cycle_time_s;

                offense.em_dps += em_v / cycle_time_s;
                offense.thermal_dps += therm_v / cycle_time_s;
                offense.kinetic_dps += kin_v / cycle_time_s;
                offense.explosive_dps += exp_v / cycle_time_s;

                if is_turret {
                    offense.turret_dps += mod_dps;
                    offense.turret_volley += mod_volley;
                } else {
                    offense.missile_dps += mod_dps;
                    offense.missile_volley += mod_volley;
                }
            } else if eff_state.is_active_or_higher() && !is_turret && !is_launcher && cycle_time_s > 0.0 {
                // Smartbombs (group 72) and other direct-damage modules (e.g. Doomsdays / Lances)
                let em = node.attr(&self.sde, attrs::EM_DAMAGE).max(0.0);
                let therm = node.attr(&self.sde, attrs::THERMAL_DAMAGE).max(0.0);
                let kin = node.attr(&self.sde, attrs::KINETIC_DAMAGE).max(0.0);
                let exp = node.attr(&self.sde, attrs::EXPLOSIVE_DAMAGE).max(0.0);
                let raw_volley = em + therm + kin + exp;
                if raw_volley > 0.0 {
                    mod_em_v = em;
                    mod_therm_v = therm;
                    mod_kin_v = kin;
                    mod_exp_v = exp;
                    mod_volley = raw_volley;
                    mod_dps = raw_volley / cycle_time_s;
                    offense.smartbomb_dps += mod_dps;
                    offense.smartbomb_volley += mod_volley;
                    offense.em_dps += em / cycle_time_s;
                    offense.thermal_dps += therm / cycle_time_s;
                    offense.kinetic_dps += kin / cycle_time_s;
                    offense.explosive_dps += exp / cycle_time_s;
                }
            }

            // Ancillary Armor Repairers get 3x (`chargedArmorDamageMultiplier`) repair when loaded with Nanite Repair Paste
            let aar_paste_mult = if is_fueled_armor_repairer && charge_node.is_some() {
                let cm = node.attr(&self.sde, attrs::CHARGED_ARMOR_DAMAGE_MULTIPLIER);
                if cm > 0.0 { cm } else { 3.0 }
            } else {
                1.0
            };

            // Active repair / shield boost / mining yield & drain
            let mining_amt = node.attr(&self.sde, attrs::MINING_AMOUNT);
            let mining_waste_prob =
                (node.attr(&self.sde, attrs::MINING_WASTE_PROBABILITY) / 100.0).clamp(0.0, 1.0);
            let mining_waste_mult = node
                .attr(&self.sde, attrs::MINING_WASTED_VOLUME_MULTIPLIER)
                .max(0.0);
            let mining_crit_chance = node
                .attr(&self.sde, attrs::MINING_CRIT_CHANCE)
                .clamp(0.0, 1.0);
            let mining_crit_bonus = node
                .attr(&self.sde, attrs::MINING_CRIT_BONUS_YIELD)
                .max(0.0);
            let (mod_mining_yps, mod_mining_drain) = if mining_amt > 0.0 && cycle_time_s > 0.0 {
                let base_yps = mining_amt / cycle_time_s;
                let drain = base_yps * (1.0 + mining_waste_prob * mining_waste_mult);
                let yps = base_yps * (1.0 + mining_crit_chance * mining_crit_bonus);
                (yps, drain)
            } else {
                (0.0, 0.0)
            };

            if eff_state.is_active_or_higher() && cycle_time_s > 0.0 {
                let sb = node.attr(&self.sde, attrs::SHIELD_BONUS);
                if sb > 0.0 {
                    shield_boost_hps += sb / cycle_time_s;
                }
                let ar = node.attr(&self.sde, attrs::ARMOR_DAMAGE_AMOUNT) * aar_paste_mult;
                if ar > 0.0 {
                    armor_repair_hps += ar / cycle_time_s;
                }
                let hr = node.attr(&self.sde, attrs::STRUCTURE_DAMAGE_AMOUNT);
                if hr > 0.0 {
                    hull_repair_hps += hr / cycle_time_s;
                }
                if mod_mining_yps > 0.0 {
                    mining.miner_yield_m3s += mod_mining_yps;
                    mining.miner_drain_m3s += mod_mining_drain;
                }
            }

            let mut inspected = BTreeMap::new();
            for &aid in &[
                attrs::CPU,
                attrs::POWER,
                attrs::DAMAGE_MULTIPLIER,
                attrs::SPEED,
                attrs::DURATION,
                attrs::CAPACITOR_NEED,
                attrs::MAX_RANGE,
                attrs::FALLOFF,
                attrs::TRACKING_SPEED,
                attrs::SHIELD_BONUS,
                attrs::ARMOR_DAMAGE_AMOUNT,
            ] {
                if let Some(&v) = node.attrs.get(&aid) {
                    inspected.insert(aid, v);
                }
            }

            let reload_time_s = node.attr(&self.sde, attrs::RELOAD_TIME) / 1000.0;
            let charge_count = match (m.charge_type_id, self.sde.numeric.types.get(&m.type_id)) {
                (Some(cid), Some(mrec)) => self
                    .sde
                    .numeric
                    .types
                    .get(&cid)
                    .map(|crec| {
                        if mrec.capacity > 0.0 && crec.volume > 0.0 {
                            (mrec.capacity / crec.volume + 1e-9).floor() as u32
                        } else {
                            0
                        }
                    })
                    .unwrap_or(0),
                _ => 0,
            };

            // Net capacitor rate in GJ/s (negative = drain, positive = Cap Booster / Nosferatu).
            // Note: Ancillary Shield Boosters consume Cap Booster charges to fuel boosts, not inject cap.
            let charge_cap_bonus = if is_fueled_shield_booster {
                0.0
            } else {
                charge_node
                    .map(|cn| cn.attr(&self.sde, attrs::CAPACITOR_BONUS))
                    .unwrap_or(0.0)
            };
            let nos_transfer = node.attr(&self.sde, attrs::POWER_TRANSFER_AMOUNT);
            let is_remote_cap_xfer = node.group_id == 67;
            let cap_rate_gjs = if eff_state.is_active_or_higher() && cycle_time_s > 0.0 {
                if charge_cap_bonus > 0.0 {
                    let clip = charge_count.max(1);
                    let reload_s = reload_time_s.max(0.0);
                    cap_consumers.push(CapConsumer::injector(
                        charge_cap_bonus,
                        cycle_time_s,
                        clip,
                        reload_s,
                    ));
                    let shots = clip as f64;
                    let total_time = shots * cycle_time_s + reload_s;
                    if total_time > 0.0 {
                        (charge_cap_bonus * shots) / total_time
                    } else {
                        0.0
                    }
                } else if nos_transfer > 0.0 && !is_remote_cap_xfer {
                    cap_consumers.push(CapConsumer::new(-nos_transfer, cycle_time_s));
                    nos_transfer / cycle_time_s
                } else if cap_need.abs() > 1e-6 {
                    -(cap_need / cycle_time_s)
                } else {
                    0.0
                }
            } else {
                0.0
            };

            // Optimal & falloff range (Turrets, Smartbombs, Missiles, Neuts, EWAR, Remote Reps).
            // Read directly from node.attrs rather than SDE attribute defaults (CCP sets falloff defaultValue=1m).
            let mut optimal_m = node.attrs.get(&attrs::MAX_RANGE).copied().unwrap_or(0.0);
            let mut falloff_m = node.attrs.get(&attrs::FALLOFF).copied().unwrap_or(0.0);
            let falloff_eff = node
                .attrs
                .get(&attrs::FALLOFF_EFFECTIVENESS)
                .copied()
                .unwrap_or(0.0);
            if falloff_m <= 0.0 && falloff_eff > 0.0 {
                falloff_m = falloff_eff;
            }
            let emp_range = node
                .attrs
                .get(&attrs::EMP_FIELD_RANGE)
                .copied()
                .unwrap_or(0.0);
            if optimal_m <= 0.0 && emp_range > 0.0 {
                optimal_m = emp_range;
            }
            let scram_range = node
                .attrs
                .get(&attrs::WARP_SCRAMBLE_RANGE)
                .copied()
                .unwrap_or(0.0);
            if optimal_m <= 0.0 && scram_range > 0.0 {
                optimal_m = scram_range;
            }
            if is_launcher && optimal_m <= 0.0 {
                if let Some(cn) = charge_node {
                    let m_vel = cn.attr(&self.sde, attrs::MAX_VELOCITY);
                    let m_delay_s = cn.attr(&self.sde, attrs::EXPLOSION_DELAY) / 1000.0;
                    if m_vel > 0.0 && m_delay_s > 0.0 {
                        optimal_m = m_vel * m_delay_s;
                    }
                }
            }

            let tracking = node.attrs.get(&attrs::TRACKING_SPEED).copied().unwrap_or(0.0);

            // Pyfa-style context-sensitive Misc column value with explicit units
            let fmt_compact = |v: f64| -> String {
                let av = v.abs();
                if av >= 1000.0 {
                    format!("{:.1}k", v / 1000.0).replace(".0k", "k")
                } else if av >= 100.0 {
                    format!("{:.0}", v)
                } else {
                    let s = format!("{:.1}", v);
                    s.strip_suffix(".0").unwrap_or(&s).to_string()
                }
            };
            let fmt_sec = |s: f64| -> String {
                let txt = format!("{:.1}", s);
                format!("{}s", txt.strip_suffix(".0").unwrap_or(&txt))
            };
            let fmt_pct = |v: f64| -> String {
                if (v - v.round()).abs() < 0.05 {
                    format!("{:.0}%", v)
                } else {
                    format!("{:.1}%", v)
                }
            };

            let is_rah = node.group_id == groups::REACTIVE_ARMOR_HARDENER
                || self.sde.has_effect(node.type_id, effects::ADAPTIVE_ARMOR_HARDENER);
            let is_web = node.group_id == groups::STASIS_WEB
                || node.group_id == groups::STASIS_GRAPPLER;
            let is_hic_point = node.group_id == groups::WARP_DISRUPT_FIELD_GENERATOR;
            let speed_factor = node.attr(&self.sde, attrs::SPEED_FACTOR);
            let warp_scram_str = node.attr(&self.sde, attrs::WARP_SCRAMBLE_STRENGTH);
            let neut_amount = node.attr(&self.sde, attrs::ENERGY_NEUT_AMOUNT);
            let sb_val = node.attr(&self.sde, attrs::SHIELD_BONUS);
            let ar_val = node.attr(&self.sde, attrs::ARMOR_DAMAGE_AMOUNT) * aar_paste_mult;
            let hr_val = node.attr(&self.sde, attrs::STRUCTURE_DAMAGE_AMOUNT);

            let (misc_info, misc_tooltip) = if is_rah {
                if eff_state.is_active_or_higher() {
                    if let Some(r) = rah_res {
                        let f = |x: f64| fmt_pct((x * 100.0 * 10.0).round() / 10.0);
                        let mode_hint = if m.rah_auto_adapt {
                            "Auto-adapted to Defense damage profile — click to edit"
                        } else {
                            "EM | Thermal | Kinetic | Explosive armor resists (independent of damage profile — click to edit)"
                        };
                        (
                            format!("{} | {} | {} | {}", f(r[0]), f(r[1]), f(r[2]), f(r[3])),
                            mode_hint.to_string(),
                        )
                    } else {
                        (
                            "15% | 15% | 15% | 15%".to_string(),
                            "Base RAH resists (click to edit)".to_string(),
                        )
                    }
                } else {
                    (String::new(), String::new())
                }
            } else if charge_cap_bonus > 0.0 && cycle_time_s > 0.0 {
                let info = if reload_time_s > 0.0 {
                    format!(
                        "{} GJ / {} (+{})",
                        fmt_compact(charge_cap_bonus),
                        fmt_sec(cycle_time_s),
                        fmt_sec(reload_time_s)
                    )
                } else {
                    format!(
                        "{} GJ / {}",
                        fmt_compact(charge_cap_bonus),
                        fmt_sec(cycle_time_s)
                    )
                };
                (
                    info,
                    "Capacitor injected per cycle in GJ (+reload time)".to_string(),
                )
            } else if is_turret && tracking > 0.0 {
                let trk = if tracking >= 10.0 {
                    format!("{:.1} rad/s", tracking)
                } else if tracking >= 1.0 {
                    format!("{:.2} rad/s", tracking)
                } else {
                    format!("{:.3} rad/s", tracking)
                };
                (trk, "Turret tracking speed (rad/s)".to_string())
            } else if is_launcher {
                if let Some(cn) = charge_node {
                    let exp_rad = cn.attr(&self.sde, attrs::AOE_CLOUD_SIZE);
                    let m_vel = cn.attr(&self.sde, attrs::MAX_VELOCITY);
                    let exp_vel = cn.attr(&self.sde, attrs::AOE_VELOCITY);
                    if exp_rad > 0.0 && m_vel > 0.0 {
                        let rad_txt = fmt_compact(exp_rad);
                        let vel_txt = fmt_compact(m_vel);
                        let tip = if exp_vel > 0.0 {
                            format!(
                                "Explosion Radius: {:.1} m · Missile Speed: {:.0} m/s · Explosion Velocity: {:.1} m/s",
                                exp_rad, m_vel, exp_vel
                            )
                        } else {
                            format!(
                                "Explosion Radius: {:.1} m · Missile Speed: {:.0} m/s",
                                exp_rad, m_vel
                            )
                        };
                        (format!("{}m · {} m/s", rad_txt, vel_txt), tip)
                    } else {
                        (String::new(), String::new())
                    }
                } else {
                    (String::new(), String::new())
                }
            } else if is_web && speed_factor < 0.0 {
                let label = if node.group_id == groups::STASIS_GRAPPLER {
                    "Target max velocity reduction at optimal (Stasis Grappler)"
                } else {
                    "Target max velocity reduction (Stasis Webifier)"
                };
                (format!("{} vel", fmt_pct(speed_factor)), label.to_string())
            } else if is_hic_point {
                if let Some(cid) = m.charge_type_id {
                    let charge_name_lower = self.sde.type_name(cid).to_lowercase();
                    let is_hic_scram = cid == 45010 || charge_name_lower.contains("scrambl");
                    if is_hic_scram {
                        (
                            "⊗ ∞ scram".to_string(),
                            "Focused Warp Scrambling Script: ∞ scram strength (blocks warp, MWD & MJD)".to_string(),
                        )
                    } else {
                        (
                            "◎ ∞ pt".to_string(),
                            "Focused Warp Disruption Script: ∞ point strength (blocks warp)".to_string(),
                        )
                    }
                } else {
                    (
                        "Bubble".to_string(),
                        "AoE Warp Disruption Bubble — load a script for focused ∞ point/scram".to_string(),
                    )
                }
            } else if warp_scram_str > 0.0 {
                let is_scram = node.attr(&self.sde, attrs::ACTIVATION_BLOCKED_STRENGTH) > 0.0
                    || node.attr(&self.sde, attrs::DISALLOW_MJD) > 0.0
                    || self.sde.type_name(node.type_id).to_lowercase().contains("scrambler");
                let strength_txt = fmt_compact(warp_scram_str);
                if is_scram {
                    (
                        format!("⊗ {} scram", strength_txt),
                        format!(
                            "Warp Scrambler strength: {} (blocks warp, MWD & MJD)",
                            strength_txt
                        ),
                    )
                } else {
                    let unit = if (warp_scram_str - 1.0).abs() < 1e-6 {
                        "pt"
                    } else {
                        "pts"
                    };
                    (
                        format!("◎ {} {}", strength_txt, unit),
                        format!("Warp Disruptor strength: {} {} (blocks warp)", strength_txt, unit),
                    )
                }
            } else if neut_amount > 0.0 && cycle_time_s > 0.0 {
                (
                    format!("-{} GJ/s", fmt_compact(neut_amount / cycle_time_s)),
                    "Energy neutralized per second (GJ/s)".to_string(),
                )
            } else if nos_transfer > 0.0 && cycle_time_s > 0.0 {
                (
                    format!("+{} GJ/s", fmt_compact(nos_transfer / cycle_time_s)),
                    "Capacitor transferred per second (GJ/s)".to_string(),
                )
            } else if sb_val > 0.0 && cycle_time_s > 0.0 {
                (
                    format!("+{} HP/s", fmt_compact(sb_val / cycle_time_s)),
                    "Shield boosted per second (HP/s)".to_string(),
                )
            } else if ar_val > 0.0 && cycle_time_s > 0.0 {
                (
                    format!("+{} HP/s", fmt_compact(ar_val / cycle_time_s)),
                    "Armor repaired per second (HP/s)".to_string(),
                )
            } else if hr_val > 0.0 && cycle_time_s > 0.0 {
                (
                    format!("+{} HP/s", fmt_compact(hr_val / cycle_time_s)),
                    "Hull repaired per second (HP/s)".to_string(),
                )
            } else if mod_mining_yps > 0.0 {
                let residue_pct = mining_waste_prob * mining_waste_mult * 100.0;
                (
                    format!("+{} m³/s", fmt_compact(mod_mining_yps)),
                    format!(
                        "{:.1} m³/cycle · {:.1} m³/s ({:.0} m³/h) · {:.1}% avg residue",
                        mining_amt,
                        mod_mining_yps,
                        mod_mining_yps * 3600.0,
                        residue_pct
                    ),
                )
            } else if !is_turret && !is_launcher {
                // Damage upgrade mods (MagStab, Gyrostab, BCS, Heat Sink)
                let dm = node.attrs.get(&attrs::DAMAGE_MULTIPLIER).copied().unwrap_or(0.0);
                let missile_dm = node.attrs.get(&213).copied().unwrap_or(0.0); // missileDamageMultiplierBonus
                let sm = node.attrs.get(&attrs::SPEED_MULTIPLIER).copied().unwrap_or(0.0);
                let eff_dm = if dm > 1.001 {
                    dm
                } else if missile_dm > 1.001 {
                    missile_dm
                } else {
                    1.0
                };
                let eff_sm = if sm > 0.0 && sm < 0.999 { sm } else { 1.0 };
                if (eff_dm > 1.001 || eff_sm < 0.999) && m.slot == SlotType::Low {
                    let dps_pct = ((eff_dm / eff_sm) - 1.0) * 100.0;
                    if dps_pct.abs() > 0.05 {
                        (
                            format!("+{:.1}% DPS", dps_pct),
                            "Combined DPS bonus (damage × rate of fire)".to_string(),
                        )
                    } else {
                        (String::new(), String::new())
                    }
                } else {
                    (String::new(), String::new())
                }
            } else {
                (String::new(), String::new())
            };

            // Record solved weapon / offensive EWAR profile for Fit Graphs
            if eff_state.is_active_or_higher() {
                if mod_volley > 0.0 && cycle_time_s > 0.0 {
                    if is_turret {
                        let reach = optimal_m + 2.0 * falloff_m;
                        max_weapon_range_m = max_weapon_range_m.max(reach);
                        graph_weapons.push(WeaponProfile::Turret {
                            em: mod_em_v,
                            thermal: mod_therm_v,
                            kinetic: mod_kin_v,
                            explosive: mod_exp_v,
                            baked_spool_mult: mod_baked_spool_mult,
                            spool_per_cycle: mod_spool_per_cycle,
                            spool_max: mod_spool_max,
                            cycle_time_s,
                            clip_size: charge_count,
                            reload_time_s,
                            optimal_m,
                            falloff_m,
                            tracking,
                        });
                    } else if is_launcher {
                        if let Some(cn) = charge_node {
                            let m_vel = cn.attr(&self.sde, attrs::MAX_VELOCITY);
                            let m_flight_s = cn.attr(&self.sde, attrs::EXPLOSION_DELAY) / 1000.0;
                            let m_exp_rad = cn.attr(&self.sde, attrs::AOE_CLOUD_SIZE).max(1.0);
                            let m_exp_vel = cn.attr(&self.sde, attrs::AOE_VELOCITY).max(1.0);
                            let raw_drf = cn.attr(&self.sde, attrs::AOE_DAMAGE_REDUCTION_FACTOR);
                            let drf = if raw_drf > 0.1 { raw_drf } else { 0.682 };
                            max_weapon_range_m = max_weapon_range_m.max(m_vel * m_flight_s);
                            graph_weapons.push(WeaponProfile::Missile {
                                em: mod_em_v,
                                thermal: mod_therm_v,
                                kinetic: mod_kin_v,
                                explosive: mod_exp_v,
                                cycle_time_s,
                                clip_size: charge_count,
                                reload_time_s,
                                velocity_ms: m_vel,
                                flight_time_s: m_flight_s,
                                explosion_radius_m: m_exp_rad,
                                explosion_velocity_ms: m_exp_vel,
                                drf,
                            });
                        }
                    } else {
                        let sb_range = optimal_m.max(emp_range);
                        if sb_range > 0.0 {
                            max_weapon_range_m = max_weapon_range_m.max(sb_range);
                            graph_weapons.push(WeaponProfile::Smartbomb {
                                em: mod_em_v,
                                thermal: mod_therm_v,
                                kinetic: mod_kin_v,
                                explosive: mod_exp_v,
                                cycle_time_s,
                                range_m: sb_range,
                            });
                        }
                    }
                }

                if is_web && speed_factor < -0.5 {
                    graph_ewar.push(OffensiveEwar::Web {
                        name: self.sde.type_name(m.type_id),
                        speed_factor_pct: speed_factor,
                        optimal_m,
                        falloff_m,
                        is_grappler: node.group_id == groups::STASIS_GRAPPLER,
                    });
                } else if node.group_id == groups::TARGET_PAINTER {
                    let sig_bonus = node.attr(&self.sde, attrs::SIGNATURE_RADIUS_BONUS);
                    if sig_bonus > 0.5 {
                        graph_ewar.push(OffensiveEwar::TargetPainter {
                            name: self.sde.type_name(m.type_id),
                            sig_bonus_pct: sig_bonus,
                            optimal_m,
                            falloff_m,
                        });
                    }
                }
            }

            module_stats.push(ModuleComputedStats {
                module_index: idx,
                type_id: m.type_id,
                available: true,
                cpu,
                power,
                calibration,
                cycle_time_s,
                cap_need,
                cap_rate_gjs,
                reload_time_s,
                charge_count,
                dps: mod_dps,
                volley: mod_volley,
                optimal_m,
                falloff_m,
                tracking,
                misc_info,
                misc_tooltip,
                heat_time_s: None,
                attributes: inspected,
            });
        }

        // --- Overheat / Thermodynamics Burnout Time Simulation per Rack ---
        let online_hi_mid_low = fit
            .modules
            .iter()
            .enumerate()
            .filter(|&(i, m)| {
                module_available[i]
                    && m.state.is_online_or_higher()
                    && matches!(m.slot, SlotType::High | SlotType::Mid | SlotType::Low)
            })
            .count();
        let total_heat_slots = fitting.high_slots_total
            + fitting.mid_slots_total
            + fitting.low_slots_total
            + fitting.rig_slots_total;
        let slot_ratio = if total_heat_slots > 0 {
            (online_hi_mid_low as f64 / total_heat_slots as f64).clamp(0.05, 1.0)
        } else {
            1.0
        };
        let heat_gen_mult = {
            let v = ship.attr(&self.sde, attrs::HEAT_GENERATION_MULTIPLIER);
            if v > 0.0 { v } else { 1.0 }
        };
        let thermo_lvl = fit.skills.level_for(attrs::THERMODYNAMICS_SKILL_ID) as f64;

        for (rack_slot, atten_attr, dissip_attr, rack_total) in [
            (
                SlotType::High,
                attrs::HEAT_ATTENUATION_HI,
                attrs::HEAT_DISSIPATION_RATE_HI,
                fitting.high_slots_total,
            ),
            (
                SlotType::Mid,
                attrs::HEAT_ATTENUATION_MED,
                attrs::HEAT_DISSIPATION_RATE_MED,
                fitting.mid_slots_total,
            ),
            (
                SlotType::Low,
                attrs::HEAT_ATTENUATION_LOW,
                attrs::HEAT_DISSIPATION_RATE_LOW,
                fitting.low_slots_total,
            ),
        ] {
            let rack_mods: Vec<RackHeatModule> = fit
                .modules
                .iter()
                .enumerate()
                .filter_map(|(i, m)| {
                    if !module_available[i]
                        || !m.state.is_online_or_higher()
                        || m.slot != rack_slot
                    {
                        return None;
                    }
                    let node = nodes.get(&NodeId::Module(i))?;
                    let ms = &module_stats[i];
                    let base_hd = node
                        .base_attrs
                        .get(&attrs::HEAT_DAMAGE)
                        .copied()
                        .unwrap_or(0.0);
                    let mut hd = node.attr(&self.sde, attrs::HEAT_DAMAGE);
                    // Fallback Thermodynamics (-5%/lvl) if not already applied via Dogma skill modifier
                    if thermo_lvl > 0.0
                        && base_hd > 0.0
                        && (hd - base_hd).abs() < 1e-6
                    {
                        hd *= (1.0 - 0.05 * thermo_lvl).max(0.0);
                    }
                    let hp = {
                        let v = node.attr(&self.sde, attrs::HP);
                        if v > 0.0 { v } else { 40.0 }
                    };
                    Some(RackHeatModule {
                        module_index: i,
                        is_overheated: node.state == ModuleState::Overheated,
                        hp,
                        heat_damage: hd,
                        heat_absorbtion: node.attr(&self.sde, attrs::HEAT_ABSORBTION_RATE_MODIFIER),
                        cycle_time_s: ms.cycle_time_s,
                        reload_time_s: ms.reload_time_s,
                        charge_count: ms.charge_count,
                    })
                })
                .collect();

            let atten = {
                let v = ship.attr(&self.sde, atten_attr);
                if v > 0.0 {
                    v
                } else {
                    default_heat_attenuation(rack_total)
                }
            };
            let dissip = {
                let v = ship.attr(&self.sde, dissip_attr);
                if v > 0.0 { v } else { 0.01 }
            };

            let burnouts = simulate_rack_heat(
                &rack_mods,
                RackHeatConfig {
                    heat_gen_mult,
                    heat_attenuation: atten,
                    dissipation_rate: dissip,
                    slot_ratio,
                },
            );
            for (mod_idx, burnout_s) in burnouts {
                if let Some(ms) = module_stats.get_mut(mod_idx) {
                    ms.heat_time_s = Some(burnout_s);
                }
            }
        }

        // --- Projected Remote Reps, Cap Transmitters & Energy Neutralizers ---
        // Iterates over all active Projected nodes (both standalone modules and modules from saved fits)
        for (nid, node) in nodes {
            if !matches!(nid, NodeId::Projected(_, _)) || !node.state.is_active_or_higher() {
                continue;
            }
            let dur_ms = node.attr(&self.sde, attrs::DURATION);
            let spd_ms = node.attr(&self.sde, attrs::SPEED);
            let cycle_s = if dur_ms > 0.0 {
                dur_ms / 1000.0
            } else if spd_ms > 0.0 {
                spd_ms / 1000.0
            } else {
                0.0
            };
            if cycle_s <= 0.0 {
                continue;
            }
            let sb = node.attr(&self.sde, attrs::SHIELD_BONUS);
            if sb > 0.0 {
                shield_boost_hps += sb / cycle_s;
            }
            let ar = node.attr(&self.sde, attrs::ARMOR_DAMAGE_AMOUNT);
            if ar > 0.0 {
                armor_repair_hps += ar / cycle_s;
            }
            let hr = node.attr(&self.sde, attrs::STRUCTURE_DAMAGE_AMOUNT);
            if hr > 0.0 {
                hull_repair_hps += hr / cycle_s;
            }
            let neut = node.attr(&self.sde, attrs::ENERGY_NEUT_AMOUNT);
            if neut > 0.0 {
                cap_consumers.push(CapConsumer::new(neut, cycle_s));
            }
            // Remote Capacitor Transmitter (group 67) transfers cap to target
            if node.group_id == 67 {
                let xfer = node.attr(&self.sde, attrs::POWER_TRANSFER_AMOUNT);
                if xfer > 0.0 {
                    cap_consumers.push(CapConsumer::new(-xfer, cycle_s));
                }
            }
        }

        // --- Drones, Fighters & Cargo ---
        let mut drone_stats = DroneStats {
            bandwidth_total: ship.attr(&self.sde, attrs::DRONE_BANDWIDTH),
            bay_total_m3: ship.attr(&self.sde, attrs::DRONE_CAPACITY),
            max_active_drones: (char_node.attr(&self.sde, attrs::MAX_ACTIVE_DRONES))
                .max(fit.skills.level_for(3436) as f64) // Drones skill ID 3436
                .round()
                .clamp(0.0, 5.0) as u32,
            fighter_bay_total_m3: ship.attr(&self.sde, attrs::FIGHTER_CAPACITY),
            fighter_tubes_total: ship.attr(&self.sde, attrs::FIGHTER_TUBES).round().max(0.0) as u32,
            cargo_total_m3: ship.attr(&self.sde, attrs::CAPACITY),
            ..Default::default()
        };

        for f in &fit.fighters {
            if let Some(rec) = self.sde.numeric.types.get(&f.type_id) {
                drone_stats.fighter_bay_used_m3 += rec.volume * (f.quantity as f64);
            }
            if f.active_count > 0 {
                drone_stats.fighter_tubes_used += 1;
            }
        }

        for c in &fit.cargo {
            if let Some(rec) = self.sde.numeric.types.get(&c.type_id) {
                drone_stats.cargo_used_m3 += rec.volume * (c.quantity as f64);
            }
        }

        for (idx, d) in fit.drones.iter().enumerate() {
            let Some(node) = nodes.get(&NodeId::Drone(idx)) else {
                continue;
            };
            let rec = &self.sde.numeric.types[&d.type_id];
            drone_stats.bay_used_m3 += rec.volume * (d.quantity as f64);

            let active = d.active_count.min(d.quantity);
            if active == 0 {
                continue;
            }
            drone_stats.active_drones += active;
            let bw = node.attr(&self.sde, attrs::DRONE_BANDWIDTH_USED);
            drone_stats.bandwidth_used += bw * (active as f64);

            let speed_ms = node.attr(&self.sde, attrs::SPEED);
            let duration_ms = node.attr(&self.sde, attrs::DURATION);
            let cycle_ms = if speed_ms > 0.0 { speed_ms } else { duration_ms };
            if cycle_ms > 0.0 {
                let cycle_s = cycle_ms / 1000.0;
                let dm = {
                    let v = node.attr(&self.sde, attrs::DAMAGE_MULTIPLIER);
                    if v > 0.0 { v } else { 1.0 }
                };
                let count = active as f64;
                let em_v = node.attr(&self.sde, attrs::EM_DAMAGE) * dm * count;
                let th_v = node.attr(&self.sde, attrs::THERMAL_DAMAGE) * dm * count;
                let ki_v = node.attr(&self.sde, attrs::KINETIC_DAMAGE) * dm * count;
                let ex_v = node.attr(&self.sde, attrs::EXPLOSIVE_DAMAGE) * dm * count;
                let volley = em_v + th_v + ki_v + ex_v;
                let dps = volley / cycle_s;
                offense.drone_dps += dps;
                offense.drone_volley += volley;
                offense.em_dps += em_v / cycle_s;
                offense.thermal_dps += th_v / cycle_s;
                offense.kinetic_dps += ki_v / cycle_s;
                offense.explosive_dps += ex_v / cycle_s;

                if volley > 0.0 {
                    let drone_ctrl_m = char_node
                        .attr(&self.sde, attrs::DRONE_CONTROL_DISTANCE)
                        .max(20_000.0);
                    let d_opt = node.attr(&self.sde, attrs::MAX_RANGE).max(1_000.0);
                    let d_fall = node.attrs.get(&attrs::FALLOFF).copied().unwrap_or(0.0).max(0.0);
                    let d_track = node.attrs.get(&attrs::TRACKING_SPEED).copied().unwrap_or(0.0);
                    let d_mwd = node.attr(&self.sde, attrs::MAX_VELOCITY).max(500.0);
                    let d_orbit_spd = node
                        .attr(&self.sde, attrs::ENTITY_CRUISE_SPEED)
                        .max(d_mwd * 0.25);
                    let d_orbit_rng = (d_opt * 0.75).max(500.0);
                    max_weapon_range_m = max_weapon_range_m.max(drone_ctrl_m);
                    graph_weapons.push(WeaponProfile::Drone {
                        em: em_v,
                        thermal: th_v,
                        kinetic: ki_v,
                        explosive: ex_v,
                        cycle_time_s: cycle_s,
                        optimal_m: d_opt,
                        falloff_m: d_fall,
                        tracking: d_track,
                        mwd_speed_ms: d_mwd,
                        orbit_speed_ms: d_orbit_spd,
                        orbit_range_m: d_orbit_rng,
                        control_range_m: drone_ctrl_m,
                    });
                }

                let drone_mining_amt = node.attr(&self.sde, attrs::MINING_AMOUNT);
                if drone_mining_amt > 0.0 {
                    let mining_cycle_s = if duration_ms > 0.0 {
                        duration_ms / 1000.0
                    } else {
                        cycle_s
                    };
                    let base_yps = (drone_mining_amt * count) / mining_cycle_s;
                    let waste_prob = (node.attr(&self.sde, attrs::MINING_WASTE_PROBABILITY) / 100.0)
                        .clamp(0.0, 1.0);
                    let waste_mult = node
                        .attr(&self.sde, attrs::MINING_WASTED_VOLUME_MULTIPLIER)
                        .max(0.0);
                    let crit_chance = node
                        .attr(&self.sde, attrs::MINING_CRIT_CHANCE)
                        .clamp(0.0, 1.0);
                    let crit_bonus = node
                        .attr(&self.sde, attrs::MINING_CRIT_BONUS_YIELD)
                        .max(0.0);
                    mining.drone_yield_m3s += base_yps * (1.0 + crit_chance * crit_bonus);
                    mining.drone_drain_m3s += base_yps * (1.0 + waste_prob * waste_mult);
                }
            }
        }

        offense.total_dps =
            offense.turret_dps + offense.missile_dps + offense.drone_dps + offense.smartbomb_dps;
        offense.total_volley = offense.turret_volley
            + offense.missile_volley
            + offense.drone_volley
            + offense.smartbomb_volley;
        mining.total_yield_m3s = mining.miner_yield_m3s + mining.drone_yield_m3s;
        mining.total_drain_m3s = mining.miner_drain_m3s + mining.drone_drain_m3s;

        // --- Defense ---
        let profile = fit.damage_profile.normalized();

        let shield_hp = ship.attr(&self.sde, attrs::SHIELD_CAPACITY).max(0.0);
        let shield_res = ResistanceProfile::from_resonances(
            ship.attr(&self.sde, attrs::SHIELD_EM_DAMAGE_RESONANCE),
            ship.attr(&self.sde, attrs::SHIELD_THERMAL_DAMAGE_RESONANCE),
            ship.attr(&self.sde, attrs::SHIELD_KINETIC_DAMAGE_RESONANCE),
            ship.attr(&self.sde, attrs::SHIELD_EXPLOSIVE_DAMAGE_RESONANCE),
        );
        let shield_ehp = shield_res.effective_hp(shield_hp, profile);

        let armor_hp = ship.attr(&self.sde, attrs::ARMOR_HP).max(0.0);
        let armor_res = ResistanceProfile::from_resonances(
            ship.attr(&self.sde, attrs::ARMOR_EM_DAMAGE_RESONANCE),
            ship.attr(&self.sde, attrs::ARMOR_THERMAL_DAMAGE_RESONANCE),
            ship.attr(&self.sde, attrs::ARMOR_KINETIC_DAMAGE_RESONANCE),
            ship.attr(&self.sde, attrs::ARMOR_EXPLOSIVE_DAMAGE_RESONANCE),
        );
        let armor_ehp = armor_res.effective_hp(armor_hp, profile);

        let hull_hp = ship.attr(&self.sde, attrs::HP).max(0.0);
        let hull_res = ResistanceProfile::from_resonances(
            ship.attr(&self.sde, attrs::EM_DAMAGE_RESONANCE),
            ship.attr(&self.sde, attrs::THERMAL_DAMAGE_RESONANCE),
            ship.attr(&self.sde, attrs::KINETIC_DAMAGE_RESONANCE),
            ship.attr(&self.sde, attrs::EXPLOSIVE_DAMAGE_RESONANCE),
        );
        let hull_ehp = hull_res.effective_hp(hull_hp, profile);

        let shield_recharge_s = ship.attr(&self.sde, attrs::SHIELD_RECHARGE_RATE) / 1000.0;
        let passive_shield_regen_hps = if shield_recharge_s > 0.0 {
            2.5 * shield_hp / shield_recharge_s
        } else {
            0.0
        };
        let passive_shield_regen_ehps = shield_res.effective_hp(passive_shield_regen_hps, profile);
        let shield_boost_ehps = shield_res.effective_hp(shield_boost_hps, profile);
        let armor_repair_ehps = armor_res.effective_hp(armor_repair_hps, profile);
        let hull_repair_ehps = hull_res.effective_hp(hull_repair_hps, profile);

        let defense = DefenseStats {
            total_hp: shield_hp + armor_hp + hull_hp,
            total_ehp: shield_ehp + armor_ehp + hull_ehp,
            shield: LayerStats {
                hp: shield_hp,
                ehp: shield_ehp,
                resists: shield_res,
            },
            armor: LayerStats {
                hp: armor_hp,
                ehp: armor_ehp,
                resists: armor_res,
            },
            hull: LayerStats {
                hp: hull_hp,
                ehp: hull_ehp,
                resists: hull_res,
            },
            passive_shield_regen_hps,
            passive_shield_regen_ehps,
            shield_boost_hps,
            shield_boost_ehps,
            armor_repair_hps,
            armor_repair_ehps,
            hull_repair_hps,
            total_tank_ehps: passive_shield_regen_ehps
                + shield_boost_ehps
                + armor_repair_ehps
                + hull_repair_ehps,
        };

        // --- Capacitor ---
        let cap_capacity = ship.attr(&self.sde, attrs::CAPACITOR_CAPACITY).max(0.0);
        let cap_recharge_s = (ship.attr(&self.sde, attrs::RECHARGE_RATE) / 1000.0).max(0.0);
        let capacitor = simulate_capacitor(cap_capacity, cap_recharge_s, &cap_consumers);

        // --- Targeting ---
        let ship_max_locks = ship.attr(&self.sde, attrs::MAX_LOCKED_TARGETS).round().max(0.0) as u32;
        let char_max_locks = char_node
            .attr(&self.sde, attrs::MAX_LOCKED_TARGETS)
            .round()
            .max(2.0) as u32;
        let radar = ship.attr(&self.sde, attrs::SCAN_RADAR_STRENGTH);
        let ladar = ship.attr(&self.sde, attrs::SCAN_LADAR_STRENGTH);
        let mag = ship.attr(&self.sde, attrs::SCAN_MAGNETOMETRIC_STRENGTH);
        let grav = ship.attr(&self.sde, attrs::SCAN_GRAVIMETRIC_STRENGTH);
        let (sensor_type, sensor_strength) = [
            ("Radar", radar),
            ("Ladar", ladar),
            ("Magnetometric", mag),
            ("Gravimetric", grav),
        ]
        .into_iter()
        .max_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
        .unwrap_or(("Unknown", 0.0));

        let targeting = TargetingStats {
            max_target_range_m: ship.attr(&self.sde, attrs::MAX_TARGET_RANGE).max(0.0),
            max_locked_targets: ship_max_locks.min(char_max_locks.max(ship_max_locks)),
            scan_resolution_mm: ship.attr(&self.sde, attrs::SCAN_RESOLUTION).max(0.0),
            sensor_strength,
            sensor_type: sensor_type.to_string(),
        };

        // --- Navigation ---
        let mass_kg = ship.attr(&self.sde, attrs::MASS).max(1.0);
        let agility = ship.attr(&self.sde, attrs::AGILITY).max(0.0);
        let align_time_s = std::f64::consts::LN_2 * agility * mass_kg / 500_000.0;
        let base_warp = {
            let bw = ship.attr(&self.sde, attrs::BASE_WARP_SPEED);
            if bw > 0.0 { bw } else { 1.0 }
        };
        let warp_mult = {
            let wm = ship.attr(&self.sde, attrs::WARP_SPEED_MULTIPLIER);
            if wm > 0.0 { wm } else { 3.0 }
        };
        let navigation = NavigationStats {
            max_velocity_ms: ship.attr(&self.sde, attrs::MAX_VELOCITY).max(0.0),
            agility,
            align_time_s,
            mass_kg,
            signature_radius_m: ship.attr(&self.sde, attrs::SIGNATURE_RADIUS).max(0.0),
            warp_speed_aus: base_warp * warp_mult,
        };

        // Resource overload warnings
        if fitting.cpu_used > fitting.cpu_output + 1e-6 {
            warnings.push(FitWarning::ResourceExceeded {
                resource: "CPU".to_string(),
                used: fitting.cpu_used,
                output: fitting.cpu_output,
            });
        }
        if fitting.power_used > fitting.power_output + 1e-6 {
            warnings.push(FitWarning::ResourceExceeded {
                resource: "Powergrid".to_string(),
                used: fitting.power_used,
                output: fitting.power_output,
            });
        }
        if fitting.calibration_used > fitting.calibration_output + 1e-6 {
            warnings.push(FitWarning::ResourceExceeded {
                resource: "Calibration".to_string(),
                used: fitting.calibration_used,
                output: fitting.calibration_output,
            });
        }
        for (label, used, total) in [
            ("High Slots", fitting.high_slots_used, fitting.high_slots_total),
            ("Medium Slots", fitting.mid_slots_used, fitting.mid_slots_total),
            ("Low Slots", fitting.low_slots_used, fitting.low_slots_total),
            ("Rig Slots", fitting.rig_slots_used, fitting.rig_slots_total),
            ("Subsystems", fitting.subsystem_slots_used, fitting.subsystem_slots_total),
            ("Turret Hardpoints", fitting.turret_hardpoints_used, fitting.turret_hardpoints_total),
            (
                "Launcher Hardpoints",
                fitting.launcher_hardpoints_used,
                fitting.launcher_hardpoints_total,
            ),
        ] {
            if used > total {
                warnings.push(FitWarning::ResourceExceeded {
                    resource: label.to_string(),
                    used: used as f64,
                    output: total as f64,
                });
            }
        }

        let ship_name = self.sde.type_name(fit.ship_type_id);
        let stats = ShipStats {
            sde_build: self.sde.build,
            sde_label: self.sde.label.clone(),
            ship_type_id: fit.ship_type_id,
            ship_name: ship_name.clone(),
            fitting,
            offense,
            mining,
            defense,
            capacitor,
            targeting,
            navigation,
            drones: drone_stats,
            module_stats,
            warnings,
        };
        let profile = FitCombatProfile {
            fit_id: fit.id.clone(),
            fit_name: fit.name.clone(),
            ship_name,
            stats: stats.clone(),
            weapons: graph_weapons,
            ewar: graph_ewar,
            cap_consumers,
            max_weapon_range_m,
        };
        (stats, profile)
    }
}
