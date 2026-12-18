import type { FitLibrary, FitState, FittedModule, ModuleState, SlotType } from '../types';

function mod(
  type_id: number,
  slot: SlotType,
  state: ModuleState = 'Active',
  charge_type_id: number | null = null,
  spool_factor: number | null = null,
): FittedModule {
  return {
    type_id,
    slot,
    state,
    charge_type_id,
    mutaplasmid_overrides: {},
    spool_factor,
  };
}

/**
 * Starter fits using authentic CCP Tranquility SDE type IDs.
 */
export function createStarterFits(): FitLibrary {
  const rifter: FitState = {
    id: 'fit-rifter-brawl',
    name: 'T2 AC Brawl',
    ship_type_id: 587, // Rifter
    folder: 'PVP/Frigates',
    tags: ['solo', 'fw', 'brawl'],
    modules: [
      mod(2889, 'High', 'Active', 21898), // 200mm AutoCannon II + Republic Fleet EMP S
      mod(2889, 'High', 'Active', 21898),
      mod(2889, 'High', 'Active', 21898),
      mod(438, 'Mid', 'Active'), // 1MN Afterburner II
      mod(448, 'Mid', 'Active'), // Warp Scrambler II
      mod(527, 'Mid', 'Active'), // Stasis Webifier II
      mod(2048, 'Low', 'Online'), // Damage Control II
      mod(20349, 'Low', 'Online'), // 400mm Steel Plates II
      mod(519, 'Low', 'Online'), // Gyrostabilizer II
      mod(519, 'Low', 'Online'),
      mod(30987, 'Rig', 'Online'), // Small Trimark Armor Pump I
      mod(30987, 'Rig', 'Online'),
      mod(31668, 'Rig', 'Online'), // Small Projectile Burst Aerator I
    ],
    drones: [],
    implants: [],
    boosters: [],
    cargo: [],
    skills: { name: 'All V', default_level: 5 },
    damage_profile: { em: 0.25, thermal: 0.25, kinetic: 0.25, explosive: 0.25 },
  };

  const caracal: FitState = {
    id: 'fit-caracal-rlml',
    name: 'RLML Kite',
    ship_type_id: 621, // Caracal
    folder: 'PVP/Cruisers',
    tags: ['kite', 'small-gang'],
    modules: [
      mod(1877, 'High', 'Active', 24495), // Rapid Light Missile Launcher II + Scourge Fury Light Missile
      mod(1877, 'High', 'Active', 24495),
      mod(1877, 'High', 'Active', 24495),
      mod(1877, 'High', 'Active', 24495),
      mod(1877, 'High', 'Active', 24495),
      mod(35659, 'Mid', 'Active'), // 50MN Y-T8 Compact Microwarpdrive
      mod(31932, 'Mid', 'Online'), // Republic Fleet Large Shield Extender
      mod(3841, 'Mid', 'Online'), // Large Shield Extender II
      mod(2281, 'Mid', 'Active'), // Multispectrum Shield Hardener II
      mod(3244, 'Mid', 'Active'), // Warp Disruptor II
      mod(2048, 'Low', 'Online'), // Damage Control II
      mod(22291, 'Low', 'Online'), // Ballistic Control System II
      mod(22291, 'Low', 'Online'),
      mod(22291, 'Low', 'Online'),
      mod(31790, 'Rig', 'Online'), // Medium Core Defense Field Extender I
      mod(31790, 'Rig', 'Online'),
    ],
    drones: [{ type_id: 2488, quantity: 2, active_count: 2 }], // Warrior II
    implants: [],
    boosters: [],
    cargo: [],
    skills: { name: 'All V', default_level: 5 },
    damage_profile: { em: 0.25, thermal: 0.25, kinetic: 0.25, explosive: 0.25 },
  };

  const vexor: FitState = {
    id: 'fit-vexor-rah',
    name: 'Armor RAH Drones',
    ship_type_id: 626, // Vexor
    folder: 'PVP/Cruisers',
    tags: ['armor', 'drones'],
    modules: [
      mod(13003, 'High', 'Active'), // Small Energy Neutralizer II
      mod(35659, 'Mid', 'Active'), // 50MN Y-T8 Compact Microwarpdrive
      mod(448, 'Mid', 'Active'), // Warp Scrambler II
      mod(527, 'Mid', 'Active'), // Stasis Webifier II
      mod(2032, 'Mid', 'Online'), // Cap Recharger II
      mod(2048, 'Low', 'Online'), // Damage Control II
      mod(20353, 'Low', 'Online'), // 1600mm Steel Plates II
      mod(11269, 'Low', 'Online'), // Multispectrum Energized Membrane II
      mod(4403, 'Low', 'Active'), // Reactive Armor Hardener
      mod(3530, 'Low', 'Active'), // Medium Armor Repairer II
      mod(31055, 'Rig', 'Online'), // Medium Trimark Armor Pump I
      mod(31055, 'Rig', 'Online'),
    ],
    drones: [{ type_id: 2185, quantity: 5, active_count: 5 }], // Hammerhead II
    implants: [],
    boosters: [],
    cargo: [],
    skills: { name: 'All V', default_level: 5 },
    damage_profile: { em: 0.25, thermal: 0.25, kinetic: 0.25, explosive: 0.25 },
  };

  const vedmak: FitState = {
    id: 'fit-vedmak-spool',
    name: 'Spooling Armor Kite',
    ship_type_id: 47270, // Vedmak
    folder: 'PVP/Cruisers',
    tags: ['triglavian', 'spool'],
    modules: [
      mod(47918, 'High', 'Active', 47930, 1.0), // Heavy Entropic Disintegrator II + Occult M
      mod(35659, 'Mid', 'Active'), // 50MN Y-T8 Compact Microwarpdrive
      mod(3244, 'Mid', 'Active'), // Warp Disruptor II
      mod(2032, 'Mid', 'Online'), // Cap Recharger II
      mod(2048, 'Low', 'Online'), // Damage Control II
      mod(47911, 'Low', 'Online'), // Entropic Radiation Sink II
      mod(47911, 'Low', 'Online'),
      mod(11269, 'Low', 'Online'), // Multispectrum Energized Membrane II
      mod(3530, 'Low', 'Active'), // Medium Armor Repairer II
      mod(2605, 'Low', 'Online'), // Nanofiber Internal Structure II
      mod(31055, 'Rig', 'Online'), // Medium Trimark Armor Pump I
    ],
    drones: [{ type_id: 2456, quantity: 5, active_count: 5 }], // Hobgoblin II
    implants: [
      { type_id: 24663, active: true }, // Zor's Custom Navigation Hyper-Link
      { type_id: 13244, active: true }, // Eifyr and Co. 'Gunslinger' Surgical Strike SS-903
    ],
    boosters: [{ type_id: 15479, active: true }], // Standard Exile Booster
    cargo: [],
    skills: { name: 'All V', default_level: 5 },
    damage_profile: { em: 0.25, thermal: 0.25, kinetic: 0.25, explosive: 0.25 },
  };

  const tengu: FitState = {
    id: 'fit-tengu-hml',
    name: 'HML Active Shield',
    ship_type_id: 29984, // Tengu
    folder: 'PVE/Strategic Cruisers',
    tags: ['t3c', 'pve'],
    modules: [
      mod(45626, 'Subsystem', 'Online'), // Tengu Core - Augmented Graviton Reactor
      mod(45591, 'Subsystem', 'Online'), // Tengu Defensive - Amplification Node
      mod(45601, 'Subsystem', 'Online'), // Tengu Offensive - Accelerated Ejection Bay
      mod(45615, 'Subsystem', 'Online'), // Tengu Propulsion - Fuel Catalyst
      mod(2410, 'High', 'Active', 2629), // Heavy Missile Launcher II + Scourge Fury Heavy Missile
      mod(2410, 'High', 'Active', 2629),
      mod(2410, 'High', 'Active', 2629),
      mod(2410, 'High', 'Active', 2629),
      mod(2410, 'High', 'Active', 2629),
      mod(2410, 'High', 'Active', 2629),
      mod(10858, 'Mid', 'Active'), // Large Shield Booster II
      mod(2281, 'Mid', 'Active'), // Multispectrum Shield Hardener II
      mod(2281, 'Mid', 'Active'),
      mod(2032, 'Mid', 'Online'), // Cap Recharger II
      mod(2032, 'Mid', 'Online'),
      mod(35659, 'Mid', 'Online'), // 50MN Y-T8 Compact Microwarpdrive
      mod(2048, 'Low', 'Online'), // Damage Control II
      mod(22291, 'Low', 'Online'), // Ballistic Control System II
      mod(22291, 'Low', 'Online'),
      mod(31408, 'Rig', 'Online'), // Medium Semiconductor Memory Cell I
      mod(31408, 'Rig', 'Online'),
    ],
    drones: [],
    implants: [{ type_id: 10228, active: true }], // Zainou 'Gnome' Shield Management SM-703
    boosters: [{ type_id: 9950, active: true }], // Standard Blue Pill Booster
    cargo: [],
    skills: { name: 'All V', default_level: 5 },
    damage_profile: { em: 0.25, thermal: 0.25, kinetic: 0.25, explosive: 0.25 },
  };

  const claymore: FitState = {
    id: 'fit-claymore-links',
    name: 'Shield/Skirmish Links',
    ship_type_id: 22468, // Claymore
    folder: 'Fleet/Command Ships',
    tags: ['links', 'command', 'shield'],
    modules: [
      mod(43555, 'High', 'Active', 42695), // Shield Command Burst II + Shield Harmonizing Charge
      mod(43555, 'High', 'Active', 42696), // Shield Command Burst II + Shield Extension Charge
      mod(43556, 'High', 'Active', 42840), // Skirmish Command Burst II + Rapid Deployment Charge
      mod(35659, 'Mid', 'Active'), // 50MN Y-T8 Compact Microwarpdrive
      mod(3841, 'Mid', 'Online'), // Large Shield Extender II
      mod(3841, 'Mid', 'Online'),
      mod(2281, 'Mid', 'Active'), // Multispectrum Shield Hardener II
      mod(2281, 'Mid', 'Active'),
      mod(2048, 'Low', 'Online'), // Damage Control II
      mod(43896, 'Rig', 'Online'), // Medium Command Processor I
      mod(31790, 'Rig', 'Online'), // Medium Core Defense Field Extender I
    ],
    drones: [],
    implants: [{ type_id: 21888, active: true }], // Shield Command Mindlink
    boosters: [],
    cargo: [],
    skills: { name: 'All V', default_level: 5 },
    damage_profile: { em: 0.25, thermal: 0.25, kinetic: 0.25, explosive: 0.25 },
  };

  return {
    version: 4,
    folders: [
      'Fleet/Command Ships',
      'PVP/Frigates',
      'PVP/Cruisers',
      'PVE/Strategic Cruisers',
    ],
    fits: [rifter, caracal, vexor, vedmak, tengu, claymore],
  };
}
