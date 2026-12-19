export type SlotType =
  | 'High'
  | 'Mid'
  | 'Low'
  | 'Rig'
  | 'Subsystem'
  | 'Drone'
  | 'Implant'
  | 'Booster'
  | 'Cargo';

export type ModuleState = 'Offline' | 'Online' | 'Active' | 'Overheated';

export interface FittedModule {
  type_id: number;
  slot: SlotType;
  state: ModuleState;
  charge_type_id?: number | null;
  mutaplasmid_overrides?: Record<string, number>;
  spool_factor?: number | null;
  rah_resists?: [number, number, number, number] | null;
  rah_auto_adapt?: boolean;
}

export interface FittedDrone {
  type_id: number;
  quantity: number;
  active_count: number;
}

export interface FittedFighter {
  type_id: number;
  quantity: number;
  active_count: number;
}

export interface FittedAugmentation {
  type_id: number;
  active: boolean;
}

export interface CargoItem {
  type_id: number;
  quantity: number;
}

export interface ProjectedEffect {
  type_id: number;
  active: boolean;
  charge_type_id?: number | null;
  count: number;
}

export interface ProjectedFitRef {
  fit_id: string;
  active: boolean;
  count: number;
}

export type AdditionsTab =
  | 'drones'
  | 'fighters'
  | 'cargo'
  | 'implants'
  | 'boosters'
  | 'projected'
  | 'command'
  | 'notes';

export interface SkillProfile {
  name: string;
  default_level: number;
  overrides?: Record<string, number>;
}

export interface DamageProfile {
  em: number;
  thermal: number;
  kinetic: number;
  explosive: number;
}

export interface FitState {
  id: string;
  name: string;
  ship_type_id: number;
  folder: string;
  tags: string[];
  modules: FittedModule[];
  drones: FittedDrone[];
  fighters?: FittedFighter[];
  implants: FittedAugmentation[];
  boosters: FittedAugmentation[];
  cargo: CargoItem[];
  projected?: ProjectedEffect[];
  projected_fits?: ProjectedFitRef[];
  command_bursts?: ProjectedEffect[];
  command_fits?: ProjectedFitRef[];
  notes?: string;
  skills: SkillProfile;
  damage_profile: DamageProfile;
  sde_build?: number | null;
}

export interface FitLibrary {
  version: number;
  folders: string[];
  fits: FitState[];
}

export interface SdeManifestEntry {
  build: number;
  label: string;
  release_date: string;
  filename: string;
  size_bytes: number;
  sha256?: string | null;
  notes?: string | null;
  source?: 'prebuilt' | 'fuzzwork';
}

export interface SdeManifest {
  latest_build: number;
  builds: SdeManifestEntry[];
}

export interface HistoricalSdeCatalogEntry {
  id: string;
  build: number;
  label: string;
  release_date: string;
  format: 'csv' | 'csv_bz2';
  base_url: string;
  approx_download_mb: number;
}

export interface HistoricalSdeCatalog {
  generated_at: string;
  entries: HistoricalSdeCatalogEntry[];
}

export interface MarketGroupNode {
  id: number;
  parent_id: number | null;
  name: string;
  has_types: boolean;
  direct_item_count: number;
  total_item_count: number;
}

export interface ItemSummary {
  type_id: number;
  name: string;
  group_id: number;
  group_name: string;
  category_id: number;
  market_group_id: number | null;
  slot: SlotType | null;
  meta_level: number;
  meta_group_id: number | null;
  meta_group_name: string;
  variation_count: number;
  is_active: boolean;
  is_overheatable: boolean;
  uses_turret_hardpoint: boolean;
  uses_launcher_hardpoint: boolean;
  rig_size: number | null;
  max_group_fitted: number | null;
  max_group_active?: number | null;
  is_cloak?: boolean;
  fits_to_ship_type: number | null;
  subsystem_slot: number | null;
  volume: number;
  drone_bandwidth: number;
  implant_slot: number | null;
  booster_slot: number | null;
  is_fighter: boolean;
  cpu: number;
  power: number;
  calibration: number;
}

export interface VariantAttrDiff {
  attribute_id: number;
  label: string;
  short_label: string;
  base_value: number;
  candidate_value: number;
  base_formatted: string;
  candidate_formatted: string;
  delta_formatted: string;
  /** +1 = candidate is better, -1 = candidate is worse, 0 = neutral */
  sentiment: -1 | 0 | 1;
  /** 1 = core stat, 2 = fitting/cost/secondary, 3 = heat/misc */
  priority: number;
}

export interface ChargeGroup {
  label: string;
  sub_top_label: string | null;
  sub_bottom_label: string | null;
  variants: ItemSummary[];
}

export interface GroupedCharges {
  top_label: string | null;
  bottom_label: string | null;
  groups: ChargeGroup[];
}

export interface ImplantSetGrade {
  grade: string;
  implants: ItemSummary[];
}

export interface ImplantSetFamily {
  family: string;
  grades: ImplantSetGrade[];
}

export interface ResistanceProfile {
  em: number;
  thermal: number;
  kinetic: number;
  explosive: number;
}

export interface LayerStats {
  hp: number;
  ehp: number;
  resists: ResistanceProfile;
}

export interface ModuleComputedStats {
  module_index: number;
  type_id: number;
  available: boolean;
  cpu: number;
  power: number;
  calibration: number;
  cycle_time_s: number;
  cap_need: number;
  cap_rate_gjs: number;
  reload_time_s: number;
  charge_count: number;
  dps: number;
  volley: number;
  optimal_m: number;
  falloff_m: number;
  tracking: number;
  misc_info: string;
  misc_tooltip: string;
  heat_time_s?: number | null;
  attributes: Record<string, number>;
}

export type FitWarning =
  | {
      kind: 'MissingType';
      type_id: number;
      slot: SlotType;
      index: number;
      message: string;
    }
  | {
      kind: 'MissingHull';
      type_id: number;
      message: string;
    }
  | {
      kind: 'ResourceExceeded';
      resource: string;
      used: number;
      output: number;
    };

export interface ShipStats {
  sde_build: number;
  sde_label: string;
  ship_type_id: number;
  ship_name: string;
  fitting: {
    cpu_used: number;
    cpu_output: number;
    power_used: number;
    power_output: number;
    calibration_used: number;
    calibration_output: number;
    high_slots_used: number;
    high_slots_total: number;
    mid_slots_used: number;
    mid_slots_total: number;
    low_slots_used: number;
    low_slots_total: number;
    rig_slots_used: number;
    rig_slots_total: number;
    subsystem_slots_used: number;
    subsystem_slots_total: number;
    turret_hardpoints_used: number;
    turret_hardpoints_total: number;
    launcher_hardpoints_used: number;
    launcher_hardpoints_total: number;
  };
  offense: {
    total_dps: number;
    turret_dps: number;
    missile_dps: number;
    drone_dps: number;
    smartbomb_dps?: number;
    total_volley: number;
    turret_volley: number;
    missile_volley: number;
    drone_volley: number;
    smartbomb_volley?: number;
    em_dps: number;
    thermal_dps: number;
    kinetic_dps: number;
    explosive_dps: number;
  };
  mining?: {
    miner_yield_m3s: number;
    drone_yield_m3s: number;
    total_yield_m3s: number;
    miner_drain_m3s: number;
    drone_drain_m3s: number;
    total_drain_m3s: number;
  };
  defense: {
    total_hp: number;
    total_ehp: number;
    shield: LayerStats;
    armor: LayerStats;
    hull: LayerStats;
    passive_shield_regen_hps: number;
    passive_shield_regen_ehps: number;
    shield_boost_hps: number;
    shield_boost_ehps: number;
    armor_repair_hps: number;
    armor_repair_ehps: number;
    hull_repair_hps: number;
    total_tank_ehps: number;
  };
  capacitor: {
    capacity: number;
    recharge_time_s: number;
    peak_recharge_gjs: number;
    total_drain_gjs: number;
    peak_delta_gjs: number;
    stable: boolean;
    stable_fraction: number;
    time_to_empty_s: number | null;
  };
  targeting: {
    max_target_range_m: number;
    max_locked_targets: number;
    scan_resolution_mm: number;
    sensor_strength: number;
    sensor_type: string;
  };
  navigation: {
    max_velocity_ms: number;
    agility: number;
    align_time_s: number;
    mass_kg: number;
    signature_radius_m: number;
    warp_speed_aus: number;
  };
  drones: {
    bandwidth_used: number;
    bandwidth_total: number;
    bay_used_m3: number;
    bay_total_m3: number;
    active_drones: number;
    max_active_drones: number;
    fighter_bay_used_m3: number;
    fighter_bay_total_m3: number;
    fighter_tubes_used: number;
    fighter_tubes_total: number;
    cargo_used_m3: number;
    cargo_total_m3: number;
  };
  module_stats: ModuleComputedStats[];
  warnings: FitWarning[];
}

export interface StatsDelta {
  baseline_build: number;
  baseline_label: string;
  current_build: number;
  current_label: string;
  dps_delta: number;
  volley_delta: number;
  ehp_delta: number;
  shield_ehp_delta: number;
  armor_ehp_delta: number;
  hull_ehp_delta: number;
  cpu_used_delta: number;
  cpu_output_delta: number;
  power_used_delta: number;
  power_output_delta: number;
  cap_stable_fraction_delta: number;
  max_velocity_delta: number;
  align_time_delta: number;
}

export interface ShareHashResult {
  hash: string;
  total_length: number;
  is_long_warning: boolean;
  warn_threshold: number;
}

export interface ZipImportResult {
  library: FitLibrary;
  used_manifest: boolean;
  warnings: string[];
}

export type GraphKind =
  | 'AppliedDps'
  | 'AppliedVolley'
  | 'ApplicationEfficiency'
  | 'CumulativeDamage'
  | 'TimeToKill'
  | 'CapacitorPct'
  | 'CapacitorGj';

export type GraphXAxis = 'DistanceKm' | 'TargetSpeedMs' | 'TargetSigM' | 'TimeS';

export interface GraphTargetProfile {
  sig_radius_m: number;
  velocity_ms: number;
  angle_deg: number;
  attacker_velocity_ms: number;
  attacker_angle_deg: number;
  distance_km: number;
  use_target_resists: boolean;
  resist_em: number;
  resist_thermal: number;
  resist_kinetic: number;
  resist_explosive: number;
  shield_hp: number;
  armor_hp: number;
  hull_hp: number;
  shield_resists?: [number, number, number, number] | null;
  armor_resists?: [number, number, number, number] | null;
  hull_resists?: [number, number, number, number] | null;
  target_ehp: number;
  target_tank_ehps: number;
  apply_fit_ewar: boolean;
  include_reloads: boolean;
}

export interface GraphRequest {
  kind: GraphKind;
  x_axis: GraphXAxis;
  x_min: number;
  x_max: number;
  steps: number;
  target: GraphTargetProfile;
}

export interface GraphSeries {
  fit_id: string;
  fit_name: string;
  ship_name: string;
  ideal_dps: number;
  ideal_volley: number;
  max_weapon_range_km: number;
  cap_stable: boolean;
  cap_stable_pct: number;
  cap_time_to_empty_s: number | null;
  ewar_summary: string[];
  xs: number[];
  ys: (number | null)[];
}
