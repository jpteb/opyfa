import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { CenterPane } from './components/CenterPane';
import { FitGraphsModal } from './components/FitGraphsModal';
import { LeftPane, type LeftTab } from './components/LeftPane';
import {
  ImportFitModal,
  MutateModuleModal,
  ShareFitModal,
  ZipImportModal,
} from './components/Modals';
import { OlderSdeModal } from './components/OlderSdeModal';
import {
  CloudSyncModal,
  CompareFitsModal,
  LocalEsiModal,
} from './components/Phase34Modals';
import { RightPane } from './components/RightPane';
import { TopToolbar } from './components/TopToolbar';
import { EVE_CLIENT_ID, SYNC_API_BASE_URL } from './config';
import { createStarterFits } from './data/starterFits';
import {
  downloadAndCompileFuzzworkSde,
  evictCachedEngine,
  fetchHistoricalSdeCatalog,
  fetchSdeManifest,
  loadSdeEngine,
  type WasmDogmaEngine,
} from './engine/wasmClient';
import { fetchMarketPrices } from './esi/marketPrices';
import {
  completeEvePkceCallbackIfPresent,
  fetchCharacterFittings,
  fetchCharacterImplants,
  fetchCharacterSkillProfile,
  refreshEveSession,
  type EveSsoSession,
} from './esi/eveSsoPkce';
import {
  CloudStorageProvider,
  defaultStorageProvider,
  type CloudSyncConfig,
} from './storage/StorageProvider';
import type {
  AdditionsTab,
  DamageProfile,
  FittedModule,
  FitLibrary,
  FitState,
  GraphRequest,
  GraphSeries,
  GroupedCharges,
  HistoricalSdeCatalog,
  HistoricalSdeCatalogEntry,
  ImplantSetFamily,
  ItemSummary,
  MarketGroupNode,
  ModuleState,
  SdeManifest,
  SdeManifestEntry,
  ShareHashResult,
  ShipStats,
  SkillProfile,
  SlotType,
  VariantAttrDiff,
  ZipImportResult,
} from './types';
import { computeFitContentHash, findDuplicateFit } from './utils/fitHash';

type MobileTab = 'browse' | 'fit' | 'stats';

function makeId(): string {
  return `fit-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 7)}`;
}

function clearFitUrlHash(): void {
  if (window.location.hash.startsWith('#fit=')) {
    window.history.replaceState(null, '', `${window.location.pathname}${window.location.search}`);
  }
}

function rigSizeName(size: number | null | undefined): string {
  switch (size) {
    case 1:
      return 'Small';
    case 2:
      return 'Medium';
    case 3:
      return 'Large';
    case 4:
      return 'Capital';
    default:
      return `Size ${size ?? '?'}`;
  }
}

export function App() {
  const [manifest, setManifest] = useState<SdeManifest | null>(null);
  const [historicalCatalog, setHistoricalCatalog] = useState<HistoricalSdeCatalog | null>(null);
  const [customSdeEntries, setCustomSdeEntries] = useState<SdeManifestEntry[]>([]);
  const [cachedSdeBuilds, setCachedSdeBuilds] = useState<Set<number>>(() => new Set());
  const [sdeBusy, setSdeBusy] = useState(false);
  const [activeBuild, setActiveBuild] = useState<number | null>(null);
  const [engine, setEngine] = useState<WasmDogmaEngine | null>(null);
  const [bootError, setBootError] = useState<string | null>(null);
  const [loadingMsg, setLoadingMsg] = useState<string>('Loading SDE & WASM engine...');

  const [library, setLibrary] = useState<FitLibrary>(() => createStarterFits());
  const [openFitIds, setOpenFitIds] = useState<string[]>([]);
  const [activeFitId, setActiveFitId] = useState<string | null>(null);
  const [selectedModuleIndices, setSelectedModuleIndices] = useState<number[]>([]);
  const [additionsTab, setAdditionsTab] = useState<AdditionsTab>('drones');

  const [leftTab, setLeftTab] = useState<LeftTab>('market');
  const [searchQuery, setSearchQuery] = useState('');
  const [slotFilter, setSlotFilter] = useState('All');
  const [ships, setShips] = useState<ItemSummary[]>([]);
  const [marketTree, setMarketTree] = useState<MarketGroupNode[]>([]);
  const [marketPrices, setMarketPrices] = useState<Map<number, number>>(() => new Map());
  const [toast, setToast] = useState<string | null>(null);

  // Phase 3 (Local ESI) & Phase 4 (Opt-In Cloud Sync)
  const [esiSession, setEsiSession] = useState<EveSsoSession | null>(null);
  const [savedSkillProfiles, setSavedSkillProfiles] = useState<SkillProfile[]>([]);
  const [cloudSession, setCloudSession] = useState<EveSsoSession | null>(null);
  const [cloudConfig, setCloudConfig] = useState<CloudSyncConfig>({
    enabled: false,
    endpoint: SYNC_API_BASE_URL,
    clientId: EVE_CLIENT_ID,
    lastRevision: 0,
  });

  // Desktop resizable pane widths
  const [leftWidth, setLeftWidth] = useState(265);
  const [rightWidth, setRightWidth] = useState(285);

  // Mobile active tab (< 1024px)
  const [mobileTab, setMobileTab] = useState<MobileTab>('fit');

  // Modals
  const [showImportModal, setShowImportModal] = useState(false);
  const [showCompareFitsModal, setShowCompareFitsModal] = useState(false);
  const [showGraphsModal, setShowGraphsModal] = useState(false);
  const [compareForcedLeftBuild, setCompareForcedLeftBuild] = useState<number | null>(null);
  const [compareForcedRightBuild, setCompareForcedRightBuild] = useState<number | null>(null);
  const [showLocalEsiModal, setShowLocalEsiModal] = useState(false);
  const [showCloudSyncModal, setShowCloudSyncModal] = useState(false);
  const [showOlderSdeModal, setShowOlderSdeModal] = useState(false);
  const [olderSdeTarget, setOlderSdeTarget] = useState<'fit' | 'compare-left' | 'compare-right'>(
    'fit',
  );
  const [olderSdeBusyId, setOlderSdeBusyId] = useState<string | null>(null);
  const [olderSdeProgress, setOlderSdeProgress] = useState<{ stage: string; pct: number } | null>(
    null,
  );
  const [olderSdeError, setOlderSdeError] = useState<string | null>(null);
  const [shareModalData, setShareModalData] = useState<{
    result: ShareHashResult;
    fullUrl: string;
  } | null>(null);
  const [zipImportData, setZipImportData] = useState<ZipImportResult | null>(null);
  const [mutateModuleIndex, setMutateModuleIndex] = useState<number | null>(null);

  const searchInputRef = useRef<HTMLInputElement | null>(null);
  const toastTimer = useRef<number | null>(null);
  const libraryRef = useRef<FitLibrary>(library);
  const effectCategoriesRef = useRef<string | null>(null);

  useEffect(() => {
    libraryRef.current = library;
  }, [library]);

  const showToast = useCallback((msg: string) => {
    setToast(msg);
    if (toastTimer.current) window.clearTimeout(toastTimer.current);
    toastTimer.current = window.setTimeout(() => setToast(null), 3200);
  }, []);

  const openFitInTab = useCallback((fitId: string) => {
    setOpenFitIds((prev) => (prev.includes(fitId) ? prev : [...prev, fitId]));
    setActiveFitId(fitId);
    setSelectedModuleIndices([]);
    setMobileTab('fit');
  }, []);

  const closeFitTab = useCallback(
    (fitId: string) => {
      setOpenFitIds((prev) => {
        const idx = prev.indexOf(fitId);
        if (idx < 0) return prev;
        const next = prev.filter((id) => id !== fitId);
        if (activeFitId === fitId) {
          const fallback = next[Math.min(idx, next.length - 1)] ?? null;
          setActiveFitId(fallback);
          setSelectedModuleIndices([]);
        }
        return next;
      });
    },
    [activeFitId],
  );

  const closeOtherTabs = useCallback((fitId: string) => {
    setOpenFitIds([fitId]);
    setActiveFitId(fitId);
    setSelectedModuleIndices([]);
  }, []);

  // Boot: handle optional PKCE callback, load manifest/SDE/WASM, IndexedDB library, and #fit=... URL hash
  useEffect(() => {
    let cancelled = false;
    async function boot() {
      try {
        // 1. Check if returning from EVE SSO PKCE redirect
        let callbackSession: EveSsoSession | null = null;
        try {
          callbackSession = await completeEvePkceCallbackIfPresent();
          if (callbackSession) {
            if (callbackSession.purpose === 'gameplay_esi') {
              await defaultStorageProvider.saveLocalEsiSession(callbackSession);
            } else {
              await defaultStorageProvider.saveCloudIdentitySession(callbackSession);
            }
          }
        } catch (oauthErr) {
          console.warn('PKCE callback error:', oauthErr);
        }

        const [mf, catalog, savedLib, settings, storedEsi, storedCloud, cachedIds] =
          await Promise.all([
            fetchSdeManifest(),
            fetchHistoricalSdeCatalog(),
            defaultStorageProvider.loadLibrary(),
            defaultStorageProvider.loadSettings(),
            defaultStorageProvider.loadLocalEsiSession(),
            defaultStorageProvider.loadCloudIdentitySession(),
            defaultStorageProvider.listCachedSdeBuilds(),
          ]);
        if (cancelled) return;

        const cachedIdSet = new Set(cachedIds);
        const prebuiltIdSet = new Set(mf.builds.map((b) => b.build));
        const validCustom = (settings.customSdeEntries ?? []).filter(
          (c) => !prebuiltIdSet.has(c.build) && cachedIdSet.has(c.build),
        );

        // Prune stale pre-compiled builds that rolled past the latest-5 window,
        // while keeping user-installed older Fuzzwork builds intact.
        const keepIds = [...mf.builds.map((b) => b.build), ...validCustom.map((c) => c.build)];
        defaultStorageProvider.pruneCachedSdes(keepIds).catch(() => {});

        setManifest(mf);
        setHistoricalCatalog(catalog);
        setCustomSdeEntries(validCustom);
        setEsiSession(callbackSession?.purpose === 'gameplay_esi' ? callbackSession : storedEsi);
        setCloudSession(
          callbackSession?.purpose === 'cloud_sync' ? callbackSession : storedCloud,
        );
        if (settings.savedSkillProfiles) setSavedSkillProfiles(settings.savedSkillProfiles);
        if (settings.cloudSync) {
          setCloudConfig({
            ...settings.cloudSync,
            endpoint: SYNC_API_BASE_URL,
            clientId: EVE_CLIENT_ID,
          });
        }

        if (callbackSession) {
          showToast(
            callbackSession.purpose === 'gameplay_esi'
              ? `Connected local ESI as ${callbackSession.characterName}`
              : `Signed in for Cloud Sync as ${callbackSession.characterName} (publicData)`,
          );
        }

        const allBootBuilds = [...mf.builds, ...validCustom];
        // Default to latest full SDE (e.g. Tranquility 3857798) if user was on an old sample build
        const savedIsOldSample =
          settings.activeSdeBuild === 2710450 || settings.activeSdeBuild === 2548210;
        const targetBuild =
          !savedIsOldSample && allBootBuilds.find((b) => b.build === settings.activeSdeBuild)
            ? settings.activeSdeBuild!
            : mf.latest_build;
        const entry = allBootBuilds.find((b) => b.build === targetBuild) ?? mf.builds[0];
        if (!entry) throw new Error('sde-manifest.json contains no builds');

        setLoadingMsg(`Loading SDE ${entry.label}...`);
        const { engine: loadedEngine } = await loadSdeEngine(entry, defaultStorageProvider);
        if (cancelled) return;

        if (entry.source !== 'fuzzwork') {
          effectCategoriesRef.current = loadedEngine.export_effect_categories_json();
        }
        cachedIdSet.add(entry.build);
        setCachedSdeBuilds(new Set([...cachedIdSet].filter((id) => keepIds.includes(id))));

        setActiveBuild(entry.build);
        setEngine(loadedEngine);
        setShips(loadedEngine.list_ships() as ItemSummary[]);
        setMarketTree(loadedEngine.get_market_tree() as MarketGroupNode[]);

        // Migrate older starter fits cleanly to v4 real Tranquility starter fits
        const starter = createStarterFits();
        const starterIds = new Set(starter.fits.map((f) => f.id));
        let initialLib: FitLibrary;
        if (!savedLib || savedLib.fits.length === 0) {
          initialLib = starter;
        } else if ((savedLib.version ?? 1) < starter.version) {
          const customUserFits = savedLib.fits.filter((f) => !starterIds.has(f.id));
          initialLib = {
            version: starter.version,
            folders: Array.from(new Set([...starter.folders, ...savedLib.folders])).sort(),
            fits: [...starter.fits, ...customUserFits],
          };
        } else {
          initialLib = savedLib;
        }
        let initialFitId =
          initialLib.fits.find((f) => f.id === settings.activeFitId)?.id ??
          initialLib.fits[0]?.id ??
          null;

        const validIds = new Set(initialLib.fits.map((f) => f.id));
        let initialOpenIds = (settings.openFitIds ?? []).filter((id) => validIds.has(id));
        if (initialFitId && !initialOpenIds.includes(initialFitId)) {
          initialOpenIds = [...initialOpenIds, initialFitId];
        }

        // Hydrate shared fit from URL fragment (#fit=...), deduplicating by total data hash,
        // and always clear #fit= from the address bar so reloads don't re-open/duplicate it.
        if (window.location.hash.startsWith('#fit=')) {
          const rawHash = window.location.hash;
          clearFitUrlHash();
          try {
            const decoded = loadedEngine.decode_share_hash(rawHash) as FitState;
            const existing = findDuplicateFit(initialLib.fits, decoded);
            if (existing) {
              initialFitId = existing.id;
              if (!initialOpenIds.includes(existing.id)) {
                initialOpenIds = [...initialOpenIds, existing.id];
              }
              showToast(`Switched to existing fit "${existing.name}"`);
            } else {
              decoded.id = makeId();
              if (!decoded.folder) decoded.folder = 'Shared';
              initialLib = {
                ...initialLib,
                folders: Array.from(new Set([...initialLib.folders, decoded.folder])),
                fits: [decoded, ...initialLib.fits],
              };
              initialFitId = decoded.id;
              initialOpenIds = [...initialOpenIds, decoded.id];
              showToast(`Loaded shared fit "${decoded.name}" from URL`);
            }
          } catch (e) {
            console.warn('Invalid #fit= fragment:', e);
          }
        }

        setLibrary(initialLib);
        setOpenFitIds(initialOpenIds);
        setActiveFitId(initialFitId);
        setLoadingMsg('');
      } catch (e) {
        if (!cancelled) {
          setBootError(e instanceof Error ? e.message : String(e));
        }
      }
    }
    boot();
    return () => {
      cancelled = true;
    };
  }, [showToast]);

  // Also handle live navigation to a #fit=... URL while the app is already open
  useEffect(() => {
    if (!engine) return;
    const onHashChange = () => {
      if (!window.location.hash.startsWith('#fit=')) return;
      const rawHash = window.location.hash;
      clearFitUrlHash();
      try {
        const decoded = engine.decode_share_hash(rawHash) as FitState;
        const existing = findDuplicateFit(libraryRef.current.fits, decoded);
        if (existing) {
          openFitInTab(existing.id);
          showToast(`Switched to existing fit "${existing.name}"`);
          return;
        }
        decoded.id = makeId();
        if (!decoded.folder) decoded.folder = 'Shared';
        setLibrary((prev) => {
          const dup = findDuplicateFit(prev.fits, decoded);
          if (dup) return prev;
          return {
            ...prev,
            folders: Array.from(new Set([...prev.folders, decoded.folder])),
            fits: [decoded, ...prev.fits],
          };
        });
        openFitInTab(decoded.id);
        showToast(`Loaded shared fit "${decoded.name}" from URL`);
      } catch (e) {
        console.warn('Invalid #fit= fragment:', e);
      }
    };
    window.addEventListener('hashchange', onHashChange);
    return () => window.removeEventListener('hashchange', onHashChange);
  }, [engine, openFitInTab, showToast]);

  // Persist fit library & settings to IndexedDB on change
  useEffect(() => {
    if (!engine) return;
    defaultStorageProvider.saveLibrary(library).catch(() => {});
  }, [library, engine]);

  useEffect(() => {
    if (!activeBuild) return;
    defaultStorageProvider
      .saveSettings({
        activeSdeBuild: activeBuild,
        activeFitId: activeFitId ?? undefined,
        openFitIds,
        cloudSync: cloudConfig,
        savedSkillProfiles,
        customSdeEntries,
      })
      .catch(() => {});
  }, [
    activeBuild,
    activeFitId,
    openFitIds,
    cloudConfig,
    savedSkillProfiles,
    customSdeEntries,
  ]);

  // Combined manifest = latest 5 pre-compiled SDEs + any manually downloaded Fuzzwork SDEs
  const effectiveManifest = useMemo<SdeManifest | null>(() => {
    if (!manifest) return null;
    const prebuiltIds = new Set(manifest.builds.map((b) => b.build));
    const merged = [
      ...manifest.builds,
      ...customSdeEntries.filter((c) => !prebuiltIds.has(c.build)),
    ].sort((a, b) => {
      const dateCmp = (b.release_date || '').localeCompare(a.release_date || '');
      return dateCmp !== 0 ? dateCmp : b.build - a.build;
    });
    return {
      latest_build: manifest.latest_build,
      builds: merged,
    };
  }, [manifest, customSdeEntries]);

  const activeFit = useMemo(
    () => library.fits.find((f) => f.id === activeFitId) ?? null,
    [library.fits, activeFitId],
  );

  const openFits = useMemo(() => {
    const byId = new Map(library.fits.map((f) => [f.id, f]));
    return openFitIds.map((id) => byId.get(id)).filter((f): f is FitState => f !== undefined);
  }, [library.fits, openFitIds]);

  const updateActiveFit = useCallback(
    (updater: (fit: FitState) => FitState) => {
      if (!activeFitId) return;
      setLibrary((prev) => ({
        ...prev,
        fits: prev.fits.map((f) => (f.id === activeFitId ? updater(f) : f)),
      }));
    },
    [activeFitId],
  );

  const loadEngineForBuild = useCallback(
    async (build: number): Promise<WasmDogmaEngine | null> => {
      if (!effectiveManifest) return null;
      const entry = effectiveManifest.builds.find((b) => b.build === build);
      if (!entry) return null;
      const { engine: loaded } = await loadSdeEngine(entry, defaultStorageProvider);
      if (entry.source !== 'fuzzwork') {
        effectCategoriesRef.current = loaded.export_effect_categories_json();
      }
      setCachedSdeBuilds((prev) => (prev.has(build) ? prev : new Set(prev).add(build)));
      return loaded;
    },
    [effectiveManifest],
  );

  // Resolve the active fit's desired SDE build (fit-specific pin, defaulting to latest)
  const desiredFitBuild = useMemo<number | null>(() => {
    if (!effectiveManifest) return null;
    const pinned = activeFit?.sde_build;
    if (pinned && effectiveManifest.builds.some((b) => b.build === pinned)) {
      return pinned;
    }
    return effectiveManifest.latest_build;
  }, [effectiveManifest, activeFit?.sde_build]);

  // Automatically sync active WASM engine when switching between fits pinned to different SDEs
  useEffect(() => {
    if (!desiredFitBuild || desiredFitBuild === activeBuild || !effectiveManifest) return;
    let cancelled = false;
    setSdeBusy(true);
    loadEngineForBuild(desiredFitBuild)
      .then((nextEngine) => {
        if (cancelled || !nextEngine) return;
        setActiveBuild(desiredFitBuild);
        setEngine(nextEngine);
        setShips(nextEngine.list_ships() as ItemSummary[]);
        setMarketTree(nextEngine.get_market_tree() as MarketGroupNode[]);
      })
      .catch((e) => {
        if (!cancelled) {
          showToast(`SDE switch failed: ${e instanceof Error ? e.message : String(e)}`);
        }
      })
      .finally(() => {
        if (!cancelled) setSdeBusy(false);
      });
    return () => {
      cancelled = true;
    };
  }, [desiredFitBuild, activeBuild, effectiveManifest, loadEngineForBuild, showToast]);

  // Set SDE build specifically on the currently active fit
  const handleSelectFitSdeBuild = useCallback(
    async (build: number) => {
      if (!effectiveManifest) return;
      const entry = effectiveManifest.builds.find((b) => b.build === build);
      if (!entry) return;
      setSdeBusy(true);
      try {
        const { engine: nextEngine, fromCache } = await loadSdeEngine(
          entry,
          defaultStorageProvider,
        );
        if (entry.source !== 'fuzzwork') {
          effectCategoriesRef.current = nextEngine.export_effect_categories_json();
        }
        setCachedSdeBuilds((prev) => new Set(prev).add(build));
        const nextPin = build === effectiveManifest.latest_build ? null : build;
        updateActiveFit((fit) => ({ ...fit, sde_build: nextPin }));
        setActiveBuild(build);
        setEngine(nextEngine);
        setShips(nextEngine.list_ships() as ItemSummary[]);
        setMarketTree(nextEngine.get_market_tree() as MarketGroupNode[]);
        showToast(
          `Fit "${activeFit?.name ?? 'Active fit'}" now uses SDE ${entry.release_date || entry.label} (${fromCache ? 'IndexedDB cache' : 'downloaded'})`,
        );
      } catch (e) {
        showToast(`SDE switch failed: ${e instanceof Error ? e.message : String(e)}`);
      } finally {
        setSdeBusy(false);
      }
    },
    [effectiveManifest, activeFit?.name, updateActiveFit, showToast],
  );

  // Manually download & preprocess an older Fuzzwork SDE locally in WebAssembly
  const handleInstallOlderSde = useCallback(
    async (entry: HistoricalSdeCatalogEntry) => {
      setOlderSdeBusyId(entry.id);
      setOlderSdeError(null);
      setOlderSdeProgress({ stage: 'Starting download…', pct: 2 });
      setSdeBusy(true);
      try {
        // Ensure we have the latest Tranquility effect categories for legacy .csv.bz2 dumps
        let fallbackCats = effectCategoriesRef.current;
        if (!fallbackCats && manifest && manifest.builds.length > 0) {
          try {
            const { engine: latestEng } = await loadSdeEngine(
              manifest.builds[0],
              defaultStorageProvider,
            );
            fallbackCats = latestEng.export_effect_categories_json();
            effectCategoriesRef.current = fallbackCats;
          } catch {
            // Fall back to heuristic categories in Rust compiler
          }
        }

        const { manifestEntry, engine: compiledEngine } = await downloadAndCompileFuzzworkSde(
          entry,
          defaultStorageProvider,
          fallbackCats,
          (stage, pct) => setOlderSdeProgress({ stage, pct }),
        );

        setCustomSdeEntries((prev) => [
          manifestEntry,
          ...prev.filter((c) => c.build !== manifestEntry.build),
        ]);
        setCachedSdeBuilds((prev) => new Set(prev).add(manifestEntry.build));

        if (olderSdeTarget === 'compare-left') {
          setCompareForcedLeftBuild(manifestEntry.build);
        } else if (olderSdeTarget === 'compare-right') {
          setCompareForcedRightBuild(manifestEntry.build);
        } else {
          updateActiveFit((fit) => ({ ...fit, sde_build: manifestEntry.build }));
          setActiveBuild(manifestEntry.build);
          setEngine(compiledEngine);
          setShips(compiledEngine.list_ships() as ItemSummary[]);
          setMarketTree(compiledEngine.get_market_tree() as MarketGroupNode[]);
        }

        setShowOlderSdeModal(false);
        setOlderSdeProgress(null);
        showToast(
          `Compiled SDE ${manifestEntry.release_date} (${Math.round(manifestEntry.size_bytes / 1024)} KB cached)`,
        );
      } catch (e) {
        setOlderSdeError(e instanceof Error ? e.message : String(e));
        setOlderSdeProgress(null);
      } finally {
        setOlderSdeBusyId(null);
        setSdeBusy(false);
      }
    },
    [manifest, olderSdeTarget, updateActiveFit, showToast],
  );

  const handleRemoveCustomSde = useCallback(
    async (build: number) => {
      evictCachedEngine(build);
      await defaultStorageProvider.deleteCachedSde(build).catch(() => {});
      setCustomSdeEntries((prev) => prev.filter((c) => c.build !== build));
      setCachedSdeBuilds((prev) => {
        const next = new Set(prev);
        next.delete(build);
        return next;
      });
      // Unpin any fits that referenced this removed custom SDE so they fall back to latest
      setLibrary((prev) => ({
        ...prev,
        fits: prev.fits.map((f) => (f.sde_build === build ? { ...f, sde_build: null } : f)),
      }));
      showToast('Removed cached older SDE from IndexedDB');
    },
    [showToast],
  );

  const calculateFitWithEngine = useCallback(
    (eng: WasmDogmaEngine, fit: FitState): ShipStats | null => {
      try {
        return eng.calculate_fit_with_context(fit, library.fits) as ShipStats;
      } catch {
        return null;
      }
    },
    [library.fits],
  );

  const computeFitGraphs = useCallback(
    (sourceFits: FitState[], req: GraphRequest): GraphSeries[] => {
      if (!engine || sourceFits.length === 0) return [];
      try {
        return engine.compute_fit_graphs(sourceFits, library.fits, req) as GraphSeries[];
      } catch (e) {
        console.error('Graph calculation error:', e);
        return [];
      }
    },
    [engine, library.fits],
  );

  // Real-time WASM calculation (resolving saved Projected & Command fits)
  const { stats, calcTimeMs } = useMemo<{
    stats: ShipStats | null;
    calcTimeMs: number | null;
  }>(() => {
    if (!engine || !activeFit) return { stats: null, calcTimeMs: null };
    const t0 = performance.now();
    try {
      const computed = engine.calculate_fit_with_context(activeFit, library.fits) as ShipStats;
      return { stats: computed, calcTimeMs: performance.now() - t0 };
    } catch (e) {
      console.error('Calculation error:', e);
      return { stats: null, calcTimeMs: null };
    }
  }, [engine, activeFit, library.fits]);

  // Market item search via WASM
  const marketItems = useMemo<ItemSummary[]>(() => {
    if (!engine) return [];
    return engine.search_items(
      searchQuery,
      slotFilter === 'All' ? undefined : slotFilter,
      150,
    ) as ItemSummary[];
  }, [engine, searchQuery, slotFilter]);

  const getItemInfo = useCallback(
    (typeId: number): ItemSummary | null => {
      if (!engine) return null;
      return (engine.get_item(typeId) as ItemSummary | null) ?? null;
    },
    [engine],
  );

  const getShipName = useCallback(
    (typeId: number): string => {
      return getItemInfo(typeId)?.name ?? `Hull #${typeId}`;
    },
    [getItemInfo],
  );

  const getMetaVariants = useCallback(
    (typeId: number): ItemSummary[] => {
      if (!engine) return [];
      return engine.get_meta_variants(typeId) as ItemSummary[];
    },
    [engine],
  );

  const getVariantDiffs = useCallback(
    (baseTypeId: number, variantTypeIds: number[]): Record<number, VariantAttrDiff[]> => {
      if (!engine || variantTypeIds.length === 0) return {};
      try {
        return engine.get_variant_diffs(baseTypeId, new Uint32Array(variantTypeIds)) as Record<
          number,
          VariantAttrDiff[]
        >;
      } catch {
        return {};
      }
    },
    [engine],
  );

  const getCompatibleCharges = useCallback(
    (typeId: number): ItemSummary[] => {
      if (!engine) return [];
      return engine.get_compatible_charges(typeId) as ItemSummary[];
    },
    [engine],
  );

  // Load live public EVE market prices asynchronously (non-blocking, 60m localStorage cache)
  useEffect(() => {
    let active = true;
    fetchMarketPrices().then((map) => {
      if (active && map.size > 0) setMarketPrices(map);
    });
    return () => {
      active = false;
    };
  }, []);

  const getPrice = useCallback(
    (typeId: number): number | undefined => marketPrices.get(typeId),
    [marketPrices],
  );

  const getGroupedCharges = useCallback(
    (typeId: number): GroupedCharges => {
      if (!engine) return { top_label: null, bottom_label: null, groups: [] };
      return engine.get_grouped_charges(typeId) as GroupedCharges;
    },
    [engine],
  );

  const implantSets = useMemo<ImplantSetFamily[]>(() => {
    if (!engine) return [];
    return engine.get_implant_sets() as ImplantSetFamily[];
  }, [engine]);

  // Local ESI actions (Phase 3)
  const handleEsiSyncSkills = useCallback(async () => {
    if (!esiSession) return;
    const { profile, session: updated } = await fetchCharacterSkillProfile(esiSession);
    setEsiSession(updated);
    await defaultStorageProvider.saveLocalEsiSession(updated);
    setSavedSkillProfiles((prev) => [
      ...prev.filter((p) => p.name !== profile.name),
      profile,
    ]);
    updateActiveFit((fit) => ({ ...fit, skills: profile }));
    showToast(`Applied ${profile.name} skills to active fit`);
  }, [esiSession, updateActiveFit, showToast]);

  const handleEsiSyncImplants = useCallback(async () => {
    if (!esiSession) return;
    const { implantTypeIds, session: updated } = await fetchCharacterImplants(esiSession);
    setEsiSession(updated);
    await defaultStorageProvider.saveLocalEsiSession(updated);
    updateActiveFit((fit) => ({
      ...fit,
      implants: implantTypeIds.map((type_id) => ({ type_id, active: true })),
    }));
    showToast(`Loaded ${implantTypeIds.length} active clone implants`);
  }, [esiSession, updateActiveFit, showToast]);

  const handleEsiImportFittings = useCallback(async () => {
    if (!esiSession) return;
    const { fits: importedFits, session: updated } = await fetchCharacterFittings(esiSession);
    setEsiSession(updated);
    await defaultStorageProvider.saveLocalEsiSession(updated);
    if (importedFits.length === 0) {
      showToast('No saved fittings returned by ESI');
      return;
    }
    const existingFits = libraryRef.current.fits;
    const newFits: FitState[] = [];
    let firstTargetId: string | null = null;
    for (const f of importedFits) {
      const dup = findDuplicateFit(existingFits, f) ?? findDuplicateFit(newFits, f);
      if (dup) {
        if (!firstTargetId) firstTargetId = dup.id;
        continue;
      }
      if (!firstTargetId) firstTargetId = f.id;
      newFits.push(f);
    }
    if (newFits.length > 0) {
      setLibrary((prev) => ({
        ...prev,
        folders: Array.from(new Set([...prev.folders, ...newFits.map((f) => f.folder)])).sort(),
        fits: [...newFits, ...prev.fits],
      }));
    }
    if (firstTargetId) openFitInTab(firstTargetId);
    showToast(
      newFits.length > 0
        ? `Imported ${newFits.length} new fittings from ESI`
        : 'All ESI fittings already exist — switched to existing fit',
    );
  }, [esiSession, openFitInTab, showToast]);

  const handleEsiDisconnect = useCallback(async () => {
    await defaultStorageProvider.saveLocalEsiSession(null);
    setEsiSession(null);
    showToast('Disconnected local ESI and wiped tokens from IndexedDB');
  }, [showToast]);

  // Opt-In Cloud Sync actions (Phase 4)
  const makeCloudProvider = useCallback(async (): Promise<CloudStorageProvider> => {
    if (!cloudSession) throw new Error('Not signed in to Cloud Sync');
    const fresh = await refreshEveSession(cloudSession);
    if (fresh !== cloudSession) {
      setCloudSession(fresh);
      await defaultStorageProvider.saveCloudIdentitySession(fresh);
    }
    return new CloudStorageProvider(SYNC_API_BASE_URL, fresh, cloudConfig.lastRevision);
  }, [cloudSession, cloudConfig]);

  const handleCloudPull = useCallback(async () => {
    const provider = await makeCloudProvider();
    const env = await provider.pullRemote();
    if (!env) {
      showToast('No remote cloud library yet — push your local library first');
      return;
    }
    setLibrary(env.library);
    if (env.library.fits.length > 0) {
      const firstId = env.library.fits[0].id;
      setOpenFitIds([firstId]);
      setActiveFitId(firstId);
    } else {
      setOpenFitIds([]);
      setActiveFitId(null);
    }
    setCloudConfig((prev) => ({
      ...prev,
      enabled: true,
      lastRevision: env.revision,
      lastSyncedAt: new Date().toLocaleTimeString(),
    }));
    showToast(`Pulled revision #${env.revision} (${env.library.fits.length} fits)`);
  }, [makeCloudProvider, showToast]);

  const handleCloudPush = useCallback(
    async (force: boolean) => {
      const provider = await makeCloudProvider();
      const env = await provider.pushRemote(library, force);
      setCloudConfig((prev) => ({
        ...prev,
        enabled: true,
        lastRevision: env.revision,
        lastSyncedAt: new Date().toLocaleTimeString(),
      }));
      showToast(`Pushed library to cloud (revision #${env.revision})`);
    },
    [makeCloudProvider, library, showToast],
  );

  const handleCloudDisconnect = useCallback(async () => {
    await defaultStorageProvider.saveCloudIdentitySession(null);
    setCloudSession(null);
    setCloudConfig((prev) => ({ ...prev, enabled: false }));
    showToast('Disabled Cloud Sync — returned to Local-Only IndexedDB mode');
  }, [showToast]);

  // Compute remaining capacity for fitting a given module item (slots, hardpoints, rig size, maxGroupFitted)
  const checkFitCapacity = useCallback(
    (fit: FitState, fitStats: ShipStats | null, item: ItemSummary): { remaining: number; reason?: string } => {
      if (!fitStats || !item.slot) return { remaining: 1 };
      const f = fitStats.fitting;

      if (item.fits_to_ship_type && item.fits_to_ship_type !== fit.ship_type_id) {
        const reqShip = getItemInfo(item.fits_to_ship_type)?.name ?? `Ship #${item.fits_to_ship_type}`;
        return {
          remaining: 0,
          reason: `${item.name} only fits on ${reqShip}`,
        };
      }

      let slotsRemaining = Infinity;
      let slotLabel = '';
      let slotsTotal = 0;
      let slotsUsed = 0;
      switch (item.slot) {
        case 'High':
          slotsUsed = f.high_slots_used;
          slotsTotal = f.high_slots_total;
          slotLabel = 'High';
          break;
        case 'Mid':
          slotsUsed = f.mid_slots_used;
          slotsTotal = f.mid_slots_total;
          slotLabel = 'Medium';
          break;
        case 'Low':
          slotsUsed = f.low_slots_used;
          slotsTotal = f.low_slots_total;
          slotLabel = 'Low';
          break;
        case 'Rig':
          slotsUsed = f.rig_slots_used;
          slotsTotal = f.rig_slots_total;
          slotLabel = 'Rig';
          break;
        case 'Subsystem':
          slotsUsed = f.subsystem_slots_used;
          slotsTotal = f.subsystem_slots_total;
          slotLabel = 'Subsystem';
          break;
        default:
          return { remaining: 1 };
      }

      if (item.slot === 'Subsystem' && item.subsystem_slot != null) {
        const occupied = fit.modules.some(
          (m) => m.slot === 'Subsystem' && getItemInfo(m.type_id)?.subsystem_slot === item.subsystem_slot,
        );
        if (occupied) {
          return {
            remaining: 0,
            reason: `${item.group_name || 'Subsystem'} slot is already filled`,
          };
        }
      }

      slotsRemaining = Math.max(0, slotsTotal - slotsUsed);
      if (slotsRemaining <= 0) {
        return {
          remaining: 0,
          reason: `No free ${slotLabel} slots (${slotsUsed} / ${slotsTotal})`,
        };
      }

      if (item.uses_turret_hardpoint) {
        const turretLeft = Math.max(0, f.turret_hardpoints_total - f.turret_hardpoints_used);
        if (turretLeft <= 0) {
          return {
            remaining: 0,
            reason: `No free Turret hardpoints (${f.turret_hardpoints_used} / ${f.turret_hardpoints_total})`,
          };
        }
        slotsRemaining = Math.min(slotsRemaining, turretLeft);
      }

      if (item.uses_launcher_hardpoint) {
        const launcherLeft = Math.max(0, f.launcher_hardpoints_total - f.launcher_hardpoints_used);
        if (launcherLeft <= 0) {
          return {
            remaining: 0,
            reason: `No free Launcher hardpoints (${f.launcher_hardpoints_used} / ${f.launcher_hardpoints_total})`,
          };
        }
        slotsRemaining = Math.min(slotsRemaining, launcherLeft);
      }

      if (item.slot === 'Rig' && item.rig_size) {
        const shipInfo = getItemInfo(fit.ship_type_id);
        if (shipInfo?.rig_size && shipInfo.rig_size !== item.rig_size) {
          return {
            remaining: 0,
            reason: `Rig size mismatch (${rigSizeName(item.rig_size)} rig cannot fit on ${rigSizeName(shipInfo.rig_size)} hull)`,
          };
        }
      }

      if (item.max_group_fitted && item.max_group_fitted > 0) {
        let sameGroupCount = 0;
        for (const m of fit.modules) {
          if (getItemInfo(m.type_id)?.group_id === item.group_id) {
            sameGroupCount += 1;
          }
        }
        const groupLeft = Math.max(0, item.max_group_fitted - sameGroupCount);
        if (groupLeft <= 0) {
          return {
            remaining: 0,
            reason: `Max ${item.max_group_fitted} ${item.group_name || 'module of this group'} allowed per ship`,
          };
        }
        slotsRemaining = Math.min(slotsRemaining, groupLeft);
      }

      return { remaining: slotsRemaining };
    },
    [getItemInfo],
  );

  const handleAddCargoItem = useCallback(
    (typeId: number, qty = 1) => {
      updateActiveFit((fit) => {
        const existing = fit.cargo.findIndex((c) => c.type_id === typeId);
        if (existing >= 0) {
          const next = [...fit.cargo];
          next[existing] = { ...next[existing], quantity: next[existing].quantity + qty };
          return { ...fit, cargo: next };
        }
        return { ...fit, cargo: [...fit.cargo, { type_id: typeId, quantity: qty }] };
      });
      const name = getItemInfo(typeId)?.name ?? `Item #${typeId}`;
      setAdditionsTab('cargo');
      showToast(`Added ${qty}x ${name} to cargo`);
    },
    [getItemInfo, updateActiveFit, showToast],
  );

  const handleAddProjected = useCallback(
    (typeId: number, defaultChargeId?: number | null) => {
      const compatible = getCompatibleCharges(typeId);
      const chargeId =
        defaultChargeId !== undefined ? defaultChargeId : (compatible[0]?.type_id ?? null);
      updateActiveFit((fit) => ({
        ...fit,
        projected: [
          ...(fit.projected ?? []),
          { type_id: typeId, active: true, charge_type_id: chargeId, count: 1 },
        ],
      }));
      const name = getItemInfo(typeId)?.name ?? `Effect #${typeId}`;
      setAdditionsTab('projected');
      showToast(`Projected ${name} onto ship`);
    },
    [getCompatibleCharges, getItemInfo, updateActiveFit, showToast],
  );

  const handleAddCommandBurst = useCallback(
    (typeId: number, defaultChargeId?: number | null) => {
      const compatible = getCompatibleCharges(typeId);
      const chargeId =
        defaultChargeId !== undefined ? defaultChargeId : (compatible[0]?.type_id ?? null);
      updateActiveFit((fit) => ({
        ...fit,
        command_bursts: [
          ...(fit.command_bursts ?? []),
          { type_id: typeId, active: true, charge_type_id: chargeId, count: 1 },
        ],
      }));
      const name = getItemInfo(typeId)?.name ?? `Burst #${typeId}`;
      setAdditionsTab('command');
      showToast(`Added ${name} fleet boost`);
    },
    [getCompatibleCharges, getItemInfo, updateActiveFit, showToast],
  );

  const handleAddProjectedFit = useCallback(
    (sourceFitId: string) => {
      if (!activeFit) return;
      const src =
        sourceFitId === activeFit.id
          ? activeFit
          : library.fits.find((f) => f.id === sourceFitId);
      if (!src) return;
      updateActiveFit((fit) => {
        const cur = fit.projected_fits ?? [];
        const existingIdx = cur.findIndex((p) => p.fit_id === sourceFitId);
        if (existingIdx >= 0) {
          return {
            ...fit,
            projected_fits: cur.map((p, i) =>
              i === existingIdx ? { ...p, active: true, count: Math.min(20, p.count + 1) } : p,
            ),
          };
        }
        return {
          ...fit,
          projected_fits: [...cur, { fit_id: sourceFitId, active: true, count: 1 }],
        };
      });
      setAdditionsTab('projected');
      const isSelf = sourceFitId === activeFit.id;
      showToast(
        isSelf
          ? `Projected [${getShipName(src.ship_type_id)}] ${src.name} onto itself`
          : `Projected [${getShipName(src.ship_type_id)}] ${src.name}`,
      );
    },
    [activeFit, library.fits, updateActiveFit, getShipName, showToast],
  );

  const handleAddCommandFit = useCallback(
    (sourceFitId: string) => {
      if (!activeFit) return;
      const src =
        sourceFitId === activeFit.id
          ? activeFit
          : library.fits.find((f) => f.id === sourceFitId);
      if (!src) return;
      updateActiveFit((fit) => {
        const cur = fit.command_fits ?? [];
        const existingIdx = cur.findIndex((c) => c.fit_id === sourceFitId);
        if (existingIdx >= 0) {
          return {
            ...fit,
            command_fits: cur.map((c, i) => (i === existingIdx ? { ...c, active: true } : c)),
          };
        }
        return {
          ...fit,
          command_fits: [...cur, { fit_id: sourceFitId, active: true, count: 1 }],
        };
      });
      setAdditionsTab('command');
      showToast(`Linked Command fit [${getShipName(src.ship_type_id)}] ${src.name}`);
    },
    [activeFit, library.fits, updateActiveFit, getShipName, showToast],
  );

  // Fit mutations
  const handleAddItemToFit = useCallback(
    (item: ItemSummary) => {
      if (!activeFit) return;

      // Non-slotted items (Charges, Deployables, Filaments, Nanite Paste, etc.) go straight to Cargo
      if (!item.slot) {
        handleAddCargoItem(item.type_id, 1);
        return;
      }

      if (item.is_fighter) {
        updateActiveFit((fit) => {
          const cur = fit.fighters ?? [];
          const existing = cur.findIndex((f) => f.type_id === item.type_id);
          if (existing >= 0) {
            const next = [...cur];
            next[existing] = {
              ...next[existing],
              quantity: next[existing].quantity + 1,
              active_count: next[existing].active_count + 1,
            };
            return { ...fit, fighters: next };
          }
          return {
            ...fit,
            fighters: [...cur, { type_id: item.type_id, quantity: 9, active_count: 9 }],
          };
        });
        setAdditionsTab('fighters');
        showToast(`Added ${item.name} to fighter bay`);
        return;
      }

      if (item.slot === 'Drone') {
        updateActiveFit((fit) => {
          const existing = fit.drones.findIndex((d) => d.type_id === item.type_id);
          if (existing >= 0) {
            const next = [...fit.drones];
            next[existing] = {
              ...next[existing],
              quantity: next[existing].quantity + 1,
              active_count: Math.min(5, next[existing].active_count + 1),
            };
            return { ...fit, drones: next };
          }
          return {
            ...fit,
            drones: [...fit.drones, { type_id: item.type_id, quantity: 5, active_count: 5 }],
          };
        });
        setAdditionsTab('drones');
        showToast(`Added ${item.name} to drone bay`);
        return;
      }
      if (item.slot === 'Implant') {
        updateActiveFit((fit) => {
          if (item.implant_slot != null) {
            const sameSlot = fit.implants.findIndex(
              (imp) => getItemInfo(imp.type_id)?.implant_slot === item.implant_slot,
            );
            if (sameSlot >= 0) {
              return {
                ...fit,
                implants: fit.implants.map((imp, i) =>
                  i === sameSlot ? { type_id: item.type_id, active: true } : imp,
                ),
              };
            }
          }
          return {
            ...fit,
            implants: [...fit.implants, { type_id: item.type_id, active: true }],
          };
        });
        setAdditionsTab('implants');
        showToast(`Plugged in ${item.name}`);
        return;
      }
      if (item.slot === 'Booster') {
        updateActiveFit((fit) => {
          if (item.booster_slot != null) {
            const sameSlot = fit.boosters.findIndex(
              (b) => getItemInfo(b.type_id)?.booster_slot === item.booster_slot,
            );
            if (sameSlot >= 0) {
              return {
                ...fit,
                boosters: fit.boosters.map((b, i) =>
                  i === sameSlot ? { type_id: item.type_id, active: true } : b,
                ),
              };
            }
          }
          return {
            ...fit,
            boosters: [...fit.boosters, { type_id: item.type_id, active: true }],
          };
        });
        setAdditionsTab('boosters');
        showToast(`Consumed ${item.name}`);
        return;
      }

      // For T3 Subsystems: verify ship compatibility first, then auto-swap if same subsystem slot is occupied
      if (item.slot === 'Subsystem') {
        if (item.fits_to_ship_type && item.fits_to_ship_type !== activeFit.ship_type_id) {
          const reqShip =
            getItemInfo(item.fits_to_ship_type)?.name ?? `Ship #${item.fits_to_ship_type}`;
          showToast(`${item.name} only fits on ${reqShip}`);
          return;
        }
        if (item.subsystem_slot != null) {
          const existingIdx = activeFit.modules.findIndex(
            (m) =>
              m.slot === 'Subsystem' &&
              getItemInfo(m.type_id)?.subsystem_slot === item.subsystem_slot,
          );
          if (existingIdx >= 0) {
            updateActiveFit((fit) => ({
              ...fit,
              modules: fit.modules.map((m, i) =>
                i === existingIdx ? { ...m, type_id: item.type_id, state: 'Online' } : m,
              ),
            }));
            showToast(`Swapped ${item.group_name || 'Subsystem'} → ${item.name}`);
            return;
          }
        }
      }

      const cap = checkFitCapacity(activeFit, stats, item);
      if (cap.remaining <= 0) {
        showToast(cap.reason ?? 'Cannot fit module: slot limit reached');
        return;
      }

      const compatible = getCompatibleCharges(item.type_id);
      updateActiveFit((fit) => {
        const isCloakItem = Boolean(item.is_cloak || item.group_id === 330);
        const hasActiveCloak = fit.modules.some((m) => {
          if (m.state !== 'Active' && m.state !== 'Overheated') return false;
          const mi = getItemInfo(m.type_id);
          return Boolean(mi?.is_cloak || mi?.group_id === 330);
        });
        const maxActive =
          item.group_id === 46 || item.group_id === 330
            ? 1
            : item.max_group_active != null && item.max_group_active > 0
              ? item.max_group_active
              : null;
        let exceedsActiveLimit = false;
        if (maxActive != null) {
          const activeInGroup = fit.modules.filter(
            (m) =>
              (m.state === 'Active' || m.state === 'Overheated') &&
              getItemInfo(m.type_id)?.group_id === item.group_id,
          ).length;
          exceedsActiveLimit = activeInGroup >= maxActive;
        }
        const initialState: ModuleState =
          item.is_active && !isCloakItem && !hasActiveCloak && !exceedsActiveLimit
            ? 'Active'
            : 'Online';

        return {
          ...fit,
          modules: [
            ...fit.modules,
            {
              type_id: item.type_id,
              slot: item.slot!,
              state: initialState,
              charge_type_id: compatible[0]?.type_id ?? null,
              mutaplasmid_overrides: {},
              spool_factor: item.group_id === 1986 ? 1.0 : null,
            },
          ],
        };
      });
    },
    [
      activeFit,
      stats,
      checkFitCapacity,
      getItemInfo,
      updateActiveFit,
      getCompatibleCharges,
      handleAddCargoItem,
      showToast,
    ],
  );

  // Enforce EVE Online module activation exclusivity:
  // 1. No other module may remain Active/Overheated while a Cloaking Device (group 330) is Active,
  //    and activating any other module while cloaked turns the Cloak to Online.
  // 2. At most `maxGroupActive` modules per limited group (e.g. group 46 Propulsion Modules:
  //    Afterburners & Microwarpdrives, limit 1) may be Active/Overheated simultaneously; activating
  //    another turns previously active module(s) in that group to Online.
  const enforceModuleActivationRules = useCallback(
    (modules: FittedModule[], prioritizedIndices: number[]): FittedModule[] => {
      const isActive = (s: ModuleState): boolean => s === 'Active' || s === 'Overheated';
      const isCloakMod = (m: FittedModule): boolean => {
        const mi = getItemInfo(m.type_id);
        return Boolean(mi?.is_cloak || mi?.group_id === 330);
      };
      const getGroupLimit = (m: FittedModule): { groupId: number; limit: number } | null => {
        const mi = getItemInfo(m.type_id);
        if (!mi) return null;
        if (mi.group_id === 46 || mi.group_id === 330) {
          return { groupId: mi.group_id, limit: 1 };
        }
        if (mi.max_group_active != null && mi.max_group_active > 0) {
          return { groupId: mi.group_id, limit: mi.max_group_active };
        }
        return null;
      };

      const next = modules.map((m) => ({ ...m }));
      const validPrio = prioritizedIndices.filter((i) => i >= 0 && i < next.length);
      const prioActiveCloaks = validPrio.filter(
        (i) => isActive(next[i].state) && isCloakMod(next[i]),
      );
      const prioActiveNonCloaks = validPrio.filter(
        (i) => isActive(next[i].state) && !isCloakMod(next[i]),
      );

      // 1. Cloak exclusivity
      if (prioActiveCloaks.length > 0 && prioActiveNonCloaks.length === 0) {
        // User activated a Cloaking Device -> turn all other Active/Overheated modules to Online
        const keepCloakIdx = prioActiveCloaks[prioActiveCloaks.length - 1];
        for (let i = 0; i < next.length; i++) {
          if (i !== keepCloakIdx && isActive(next[i].state)) {
            next[i] = { ...next[i], state: 'Online' };
          }
        }
        return next;
      }

      if (prioActiveNonCloaks.length > 0) {
        // User activated non-cloak module(s) -> turn any active Cloaking Device to Online
        for (let i = 0; i < next.length; i++) {
          if (isCloakMod(next[i]) && isActive(next[i].state)) {
            next[i] = { ...next[i], state: 'Online' };
          }
        }
      } else {
        // General invariant check: if any cloak is active, suppress all other active modules
        const activeCloakIdx = next.findIndex((m) => isActive(m.state) && isCloakMod(m));
        if (activeCloakIdx >= 0) {
          for (let i = 0; i < next.length; i++) {
            if (i !== activeCloakIdx && isActive(next[i].state)) {
              next[i] = { ...next[i], state: 'Online' };
            }
          }
          return next;
        }
      }

      // 2. Per-group maxGroupActive enforcement (prioritized modules keep precedence)
      const prioSet = new Set(validPrio);
      const order: number[] = [...validPrio];
      for (let i = 0; i < next.length; i++) {
        if (!prioSet.has(i)) order.push(i);
      }
      const activeByGroup = new Map<number, number>();
      for (const i of order) {
        if (!isActive(next[i].state)) continue;
        const gl = getGroupLimit(next[i]);
        if (!gl) continue;
        const used = activeByGroup.get(gl.groupId) ?? 0;
        if (used >= gl.limit) {
          next[i] = { ...next[i], state: 'Online' };
        } else {
          activeByGroup.set(gl.groupId, used + 1);
        }
      }

      return next;
    },
    [getItemInfo],
  );

  const handleDropItemToAdditions = useCallback(
    (item: ItemSummary, tab: AdditionsTab) => {
      if (tab === 'cargo') {
        handleAddCargoItem(item.type_id, 1);
      } else if (tab === 'projected') {
        handleAddProjected(item.type_id);
      } else if (tab === 'command') {
        handleAddCommandBurst(item.type_id);
      } else {
        handleAddItemToFit(item);
      }
    },
    [handleAddCargoItem, handleAddProjected, handleAddCommandBurst, handleAddItemToFit],
  );

  const handleCycleModuleState = useCallback(
    (idx: number, shiftKey: boolean) => {
      if (!activeFit) return;
      const mod = activeFit.modules[idx];
      if (!mod) return;
      const info = getItemInfo(mod.type_id);
      let nextState: ModuleState;

      if (shiftKey && info?.is_overheatable) {
        nextState = mod.state === 'Overheated' ? 'Active' : 'Overheated';
      } else {
        const states: ModuleState[] = ['Offline', 'Online'];
        if (info?.is_active) states.push('Active');
        if (info?.is_overheatable) states.push('Overheated');
        const curPos = states.indexOf(mod.state);
        nextState = states[(curPos + 1) % states.length];
      }

      updateActiveFit((fit) => {
        const updated = fit.modules.map((m, i) => (i === idx ? { ...m, state: nextState } : m));
        return {
          ...fit,
          modules: enforceModuleActivationRules(updated, [idx]),
        };
      });
    },
    [activeFit, getItemInfo, updateActiveFit, enforceModuleActivationRules],
  );

  const handleSetModulesState = useCallback(
    (indices: number[], state: ModuleState) => {
      const idxSet = new Set(indices);
      updateActiveFit((fit) => {
        const updated = fit.modules.map((m, i) => {
          if (!idxSet.has(i)) return m;
          const info = getItemInfo(m.type_id);
          if (state === 'Active' && !info?.is_active) return m;
          if (state === 'Overheated' && !info?.is_overheatable) return m;
          return { ...m, state };
        });
        return {
          ...fit,
          modules: enforceModuleActivationRules(updated, indices),
        };
      });
    },
    [getItemInfo, updateActiveFit, enforceModuleActivationRules],
  );

  const handleChangeModulesCharge = useCallback(
    (indices: number[], chargeId: number | null) => {
      if (!activeFit) return;
      const idxSet = new Set(indices);
      const compatCache = new Map<number, Set<number>>();
      const isChargeCompatible = (modTypeId: number, cid: number): boolean => {
        let set = compatCache.get(modTypeId);
        if (!set) {
          set = new Set(getCompatibleCharges(modTypeId).map((c) => c.type_id));
          compatCache.set(modTypeId, set);
        }
        return set.has(cid);
      };

      const targetIndices = new Set<number>();
      activeFit.modules.forEach((m, i) => {
        if (!idxSet.has(i)) return;
        if (chargeId === null) {
          if (m.charge_type_id != null) targetIndices.add(i);
        } else if (isChargeCompatible(m.type_id, chargeId)) {
          targetIndices.add(i);
        }
      });

      updateActiveFit((fit) => ({
        ...fit,
        modules: fit.modules.map((m, i) =>
          targetIndices.has(i) ? { ...m, charge_type_id: chargeId } : m,
        ),
      }));

      if (indices.length > 1) {
        if (chargeId === null) {
          showToast(`Unloaded charges from ${targetIndices.size} modules`);
        } else {
          const chargeName = getItemInfo(chargeId)?.name ?? `Charge #${chargeId}`;
          showToast(`Loaded ${chargeName} into ${targetIndices.size} modules`);
        }
      }
    },
    [activeFit, getCompatibleCharges, getItemInfo, updateActiveFit, showToast],
  );

  const handleSwapModulesVariant = useCallback(
    (indices: number[], newTypeId: number) => {
      const idxSet = new Set(indices);
      const newCompat = new Set(getCompatibleCharges(newTypeId).map((c) => c.type_id));
      updateActiveFit((fit) => {
        const updated = fit.modules.map((m, i) => {
          if (!idxSet.has(i)) return m;
          const keepCharge =
            m.charge_type_id != null && newCompat.has(m.charge_type_id) ? m.charge_type_id : null;
          return { ...m, type_id: newTypeId, charge_type_id: keepCharge };
        });
        return {
          ...fit,
          modules: enforceModuleActivationRules(updated, indices),
        };
      });
    },
    [getCompatibleCharges, updateActiveFit, enforceModuleActivationRules],
  );

  const previewVariantSwap = useCallback(
    (indices: number[], newTypeId: number): ShipStats | null => {
      if (!engine || !activeFit || indices.length === 0) return null;
      const idxSet = new Set(indices);
      const newCompat = new Set(getCompatibleCharges(newTypeId).map((c) => c.type_id));
      const updated = activeFit.modules.map((m, i) => {
        if (!idxSet.has(i)) return m;
        const keepCharge =
          m.charge_type_id != null && newCompat.has(m.charge_type_id) ? m.charge_type_id : null;
        return { ...m, type_id: newTypeId, charge_type_id: keepCharge };
      });
      const hypothetical: FitState = {
        ...activeFit,
        modules: enforceModuleActivationRules(updated, indices),
      };
      try {
        return engine.calculate_fit_with_context(hypothetical, library.fits) as ShipStats;
      } catch {
        return null;
      }
    },
    [engine, activeFit, library.fits, getCompatibleCharges, enforceModuleActivationRules],
  );

  const handleDuplicateModule = useCallback(
    (idx: number) => {
      if (!activeFit) return;
      const src = activeFit.modules[idx];
      if (!src) return;
      const info = getItemInfo(src.type_id);
      if (info) {
        const cap = checkFitCapacity(activeFit, stats, info);
        if (cap.remaining <= 0) {
          showToast(cap.reason ?? 'Cannot duplicate module: slot limit reached');
          return;
        }
      }
      updateActiveFit((fit) => {
        const cur = fit.modules[idx];
        if (!cur) return fit;
        const copy = structuredClone(cur);
        const next = [...fit.modules];
        next.splice(idx + 1, 0, copy);
        return { ...fit, modules: enforceModuleActivationRules(next, [idx]) };
      });
    },
    [
      activeFit,
      stats,
      getItemInfo,
      checkFitCapacity,
      updateActiveFit,
      enforceModuleActivationRules,
      showToast,
    ],
  );

  const handleFillWithModule = useCallback(
    (idx: number) => {
      if (!activeFit) return;
      const src = activeFit.modules[idx];
      if (!src) return;
      const info = getItemInfo(src.type_id);
      if (!info) return;
      const cap = checkFitCapacity(activeFit, stats, info);
      if (cap.remaining <= 0 || !Number.isFinite(cap.remaining)) {
        showToast(cap.reason ?? 'No remaining slots to fill');
        return;
      }
      const count = cap.remaining;
      updateActiveFit((fit) => {
        const cur = fit.modules[idx];
        if (!cur) return fit;
        const copies = Array.from({ length: count }, () => structuredClone(cur));
        const next = [...fit.modules];
        next.splice(idx + 1, 0, ...copies);
        return { ...fit, modules: enforceModuleActivationRules(next, [idx]) };
      });
      showToast(`Filled ${count} remaining ${count === 1 ? 'slot' : 'slots'} with ${info.name}`);
    },
    [
      activeFit,
      stats,
      getItemInfo,
      checkFitCapacity,
      updateActiveFit,
      enforceModuleActivationRules,
      showToast,
    ],
  );

  const handleRemoveModules = useCallback(
    (indices: number[]) => {
      if (indices.length === 0) return;
      const idxSet = new Set(indices);
      updateActiveFit((fit) => ({
        ...fit,
        modules: fit.modules.filter((_, i) => !idxSet.has(i)),
      }));
      setSelectedModuleIndices([]);
    },
    [updateActiveFit],
  );

  // Import EFT, DNA, Pyfa/EVE XML, or #fit=... share URL text (deduplicating by canonical fit hash)
  const handleImportText = useCallback(
    (raw: string): string | null => {
      if (!engine) return 'Engine not initialized';
      const trimmed = raw.trim().replace(/^\uFEFF/, '');
      try {
        // Pyfa / EVE Online XML export (<fittings>...</fittings> or <fitting ...>)
        const lowerStart = trimmed.slice(0, 64).toLowerCase();
        if (
          lowerStart.startsWith('<?xml') ||
          lowerStart.startsWith('<fittings') ||
          lowerStart.startsWith('<fitting')
        ) {
          const res = engine.parse_xml(trimmed) as { fits: FitState[]; warnings: string[] };
          const parsedFits = res.fits ?? [];
          if (parsedFits.length === 0) return 'No valid <fitting> entries found in XML';

          const existingHashes = new Map(
            libraryRef.current.fits.map((f) => [computeFitContentHash(f), f]),
          );
          const toAdd: FitState[] = [];
          let skippedDupes = 0;
          let firstExistingId: string | null = null;
          const folder = parsedFits.length > 1 ? 'Pyfa XML' : 'Imported';

          for (const fit of parsedFits) {
            const hash = computeFitContentHash(fit);
            const existing = existingHashes.get(hash);
            if (existing) {
              skippedDupes += 1;
              if (!firstExistingId) firstExistingId = existing.id;
              continue;
            }
            const nextFit: FitState = {
              ...fit,
              id: makeId(),
              folder: fit.folder || folder,
            };
            existingHashes.set(hash, nextFit);
            toAdd.push(nextFit);
          }

          if (toAdd.length === 0 && firstExistingId) {
            openFitInTab(firstExistingId);
            showToast(
              parsedFits.length === 1
                ? 'Fit already exists — switched to existing fit'
                : `All ${parsedFits.length} XML fits already exist in library`,
            );
            return null;
          }

          setLibrary((prev) => ({
            ...prev,
            folders: Array.from(new Set([...prev.folders, ...toAdd.map((f) => f.folder)])).sort(),
            fits: [...toAdd, ...prev.fits],
          }));
          openFitInTab(toAdd[0].id);

          const warnSuffix =
            res.warnings.length > 0 ? ` (${res.warnings.length} warnings)` : '';
          if (toAdd.length === 1 && skippedDupes === 0) {
            showToast(`Imported "${toAdd[0].name}" from XML${warnSuffix}`);
          } else {
            const dupSuffix = skippedDupes > 0 ? `, ${skippedDupes} duplicate(s) skipped` : '';
            showToast(`Imported ${toAdd.length} fit(s) from Pyfa XML${dupSuffix}${warnSuffix}`);
          }
          return null;
        }

        let imported: FitState;
        let warnings: string[] = [];
        if (trimmed.includes('#fit=') || trimmed.startsWith('fit=')) {
          imported = engine.decode_share_hash(trimmed) as FitState;
        } else if (trimmed.startsWith('[')) {
          const res = engine.parse_eft(trimmed) as { fit: FitState; warnings: string[] };
          imported = res.fit;
          warnings = res.warnings;
        } else {
          imported = engine.parse_dna(trimmed) as FitState;
        }

        const existing = findDuplicateFit(libraryRef.current.fits, imported);
        if (existing) {
          openFitInTab(existing.id);
          showToast(`Fit "${existing.name}" already exists — switched to existing fit`);
          return null;
        }

        imported.id = makeId();
        imported.folder = imported.folder || 'Imported';
        setLibrary((prev) => {
          const dup = findDuplicateFit(prev.fits, imported);
          if (dup) return prev;
          return {
            ...prev,
            folders: Array.from(new Set([...prev.folders, imported.folder])),
            fits: [imported, ...prev.fits],
          };
        });
        openFitInTab(imported.id);
        showToast(
          warnings.length > 0
            ? `Imported "${imported.name}" (${warnings.length} warnings)`
            : `Imported "${imported.name}"`,
        );
        return null;
      } catch (e) {
        return e instanceof Error ? e.message : String(e);
      }
    },
    [engine, openFitInTab, showToast],
  );

  const handleImportXmlFile = useCallback(
    async (file: File) => {
      try {
        const text = await file.text();
        const err = handleImportText(text);
        if (err) {
          showToast(`XML import failed: ${err}`);
        }
      } catch (e) {
        showToast(`XML import failed: ${e instanceof Error ? e.message : String(e)}`);
      }
    },
    [handleImportText, showToast],
  );

  const handleCopyEft = useCallback(() => {
    if (!engine || !activeFit) return;
    const eft = engine.export_eft(activeFit);
    navigator.clipboard?.writeText(eft).catch(() => {});
    showToast(`Copied "${activeFit.name}" EFT to clipboard`);
  }, [engine, activeFit, showToast]);

  const handleCopyDna = useCallback(() => {
    if (!engine || !activeFit) return;
    const dna = engine.export_dna(activeFit);
    navigator.clipboard?.writeText(dna).catch(() => {});
    showToast('Copied EVE DNA string');
  }, [engine, activeFit, showToast]);

  const handleOpenShare = useCallback(() => {
    if (!engine || !activeFit) return;
    const baseUrl = `${window.location.origin}${window.location.pathname}`;
    const result = engine.encode_share_hash(activeFit, baseUrl.length) as ShareHashResult;
    const fullUrl = `${baseUrl}${result.hash}`;
    setShareModalData({ result, fullUrl });
  }, [engine, activeFit]);

  // Portable .zip library export & import
  const handleExportZip = useCallback(() => {
    if (!engine) return;
    try {
      const bytes = engine.export_library_zip(library);
      const blob = new Blob([new Uint8Array(bytes)], { type: 'application/zip' });
      const url = URL.createObjectURL(blob);
      const a = document.createElement('a');
      a.href = url;
      a.download = `opyfa-fits-${new Date().toISOString().slice(0, 10)}.zip`;
      a.click();
      URL.revokeObjectURL(url);
      showToast(`Exported ${library.fits.length} fits to .zip`);
    } catch (e) {
      showToast(`ZIP export failed: ${e instanceof Error ? e.message : String(e)}`);
    }
  }, [engine, library, showToast]);

  const handleImportZipFile = useCallback(
    async (file: File) => {
      if (!engine) return;
      try {
        const bytes = new Uint8Array(await file.arrayBuffer());
        const res = engine.import_library_zip(bytes) as ZipImportResult;
        setZipImportData(res);
      } catch (e) {
        showToast(`ZIP import failed: ${e instanceof Error ? e.message : String(e)}`);
      }
    },
    [engine, showToast],
  );

  const handleConfirmZipImport = useCallback(
    (mode: 'merge_skip' | 'merge_rename' | 'replace') => {
      if (!zipImportData) return;
      const incoming = zipImportData.library;
      let firstTargetId: string | null = null;
      let addedCount = 0;
      setLibrary((prev) => {
        const ensureIds = (fits: FitState[]) => fits.map((f) => ({ ...f, id: f.id || makeId() }));
        if (mode === 'replace') {
          const replaced = { ...incoming, fits: ensureIds(incoming.fits) };
          const firstId = replaced.fits[0]?.id ?? null;
          setOpenFitIds(firstId ? [firstId] : []);
          setActiveFitId(firstId);
          addedCount = replaced.fits.length;
          return replaced;
        }
        const existingKeys = new Set(
          prev.fits.map((f) => `${f.folder}|${f.ship_type_id}|${f.name.toLowerCase()}`),
        );
        const existingHashes = new Map(prev.fits.map((f) => [computeFitContentHash(f), f.id]));
        const mergedFits = [...prev.fits];
        for (const rawFit of incoming.fits) {
          const contentHash = computeFitContentHash(rawFit);
          const dupId = existingHashes.get(contentHash);
          if (dupId) {
            if (!firstTargetId) firstTargetId = dupId;
            continue;
          }
          const fit = { ...rawFit, id: makeId() };
          const key = `${fit.folder}|${fit.ship_type_id}|${fit.name.toLowerCase()}`;
          if (existingKeys.has(key)) {
            if (mode === 'merge_skip') continue;
            fit.name = `${fit.name} (Imported)`;
          }
          if (!firstTargetId) firstTargetId = fit.id;
          existingKeys.add(`${fit.folder}|${fit.ship_type_id}|${fit.name.toLowerCase()}`);
          existingHashes.set(contentHash, fit.id);
          mergedFits.push(fit);
          addedCount += 1;
        }
        return {
          version: prev.version ?? 4,
          folders: Array.from(new Set([...prev.folders, ...incoming.folders])).sort(),
          fits: mergedFits,
        };
      });
      if (firstTargetId && mode !== 'replace') {
        openFitInTab(firstTargetId);
      }
      showToast(
        addedCount > 0
          ? `Imported ${addedCount} fits (${mode.replace('_', ' ')})`
          : 'All fits in archive already exist',
      );
      setZipImportData(null);
    },
    [zipImportData, openFitInTab, showToast],
  );

  // Global keyboard shortcuts (Ctrl+K / '/', Del, Ctrl+C, Ctrl+V)
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement | null;
      const isEditing =
        target &&
        (target.tagName === 'INPUT' ||
          target.tagName === 'TEXTAREA' ||
          target.tagName === 'SELECT' ||
          target.isContentEditable);

      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') {
        e.preventDefault();
        searchInputRef.current?.focus();
        searchInputRef.current?.select();
        return;
      }

      if (!isEditing && e.key === '/') {
        e.preventDefault();
        searchInputRef.current?.focus();
        return;
      }

      if (!isEditing && e.key === 'Escape' && selectedModuleIndices.length > 0) {
        setSelectedModuleIndices([]);
        return;
      }

      if (!isEditing && (e.key === 'Delete' || e.key === 'Backspace') && selectedModuleIndices.length > 0) {
        e.preventDefault();
        handleRemoveModules(selectedModuleIndices);
        return;
      }

      if (!isEditing && (e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'c') {
        const selection = window.getSelection()?.toString();
        if (!selection && activeFit) {
          e.preventDefault();
          handleCopyEft();
        }
      }
    };

    const onPaste = (e: ClipboardEvent) => {
      const target = e.target as HTMLElement | null;
      if (target && (target.tagName === 'INPUT' || target.tagName === 'TEXTAREA')) return;
      const text = e.clipboardData?.getData('text/plain');
      const trimmed = text?.trim() ?? '';
      const lower = trimmed.slice(0, 64).toLowerCase();
      if (
        trimmed &&
        (trimmed.startsWith('[') ||
          trimmed.includes('::') ||
          lower.startsWith('<?xml') ||
          lower.startsWith('<fittings') ||
          lower.startsWith('<fitting'))
      ) {
        e.preventDefault();
        handleImportText(trimmed);
      }
    };

    window.addEventListener('keydown', onKeyDown);
    window.addEventListener('paste', onPaste);
    return () => {
      window.removeEventListener('keydown', onKeyDown);
      window.removeEventListener('paste', onPaste);
    };
  }, [selectedModuleIndices, activeFit, handleRemoveModules, handleCopyEft, handleImportText]);

  // Resizable desktop splitters
  const startDragLeft = (e: React.MouseEvent) => {
    e.preventDefault();
    const startX = e.clientX;
    const startW = leftWidth;
    const onMove = (ev: MouseEvent) => {
      setLeftWidth(Math.min(440, Math.max(210, startW + (ev.clientX - startX))));
    };
    const onUp = () => {
      window.removeEventListener('mousemove', onMove);
      window.removeEventListener('mouseup', onUp);
    };
    window.addEventListener('mousemove', onMove);
    window.addEventListener('mouseup', onUp);
  };

  const startDragRight = (e: React.MouseEvent) => {
    e.preventDefault();
    const startX = e.clientX;
    const startW = rightWidth;
    const onMove = (ev: MouseEvent) => {
      setRightWidth(Math.min(460, Math.max(250, startW - (ev.clientX - startX))));
    };
    const onUp = () => {
      window.removeEventListener('mousemove', onMove);
      window.removeEventListener('mouseup', onUp);
    };
    window.addEventListener('mousemove', onMove);
    window.addEventListener('mouseup', onUp);
  };

  if (bootError) {
    return (
      <div className="boot-screen">
        <h2>Failed to initialize opyfa</h2>
        <p className="mono text-danger">{bootError}</p>
      </div>
    );
  }

  if (!engine) {
    return (
      <div className="boot-screen">
        <div className="boot-spinner" />
        <p className="mono muted">{loadingMsg}</p>
      </div>
    );
  }

  const cpuPct =
    stats && stats.fitting.cpu_output > 0
      ? (stats.fitting.cpu_used / stats.fitting.cpu_output) * 100
      : 0;
  const pgPct =
    stats && stats.fitting.power_output > 0
      ? (stats.fitting.power_used / stats.fitting.power_output) * 100
      : 0;

  return (
    <div
      className="app-shell"
      onDragOver={(e) => {
        if (e.dataTransfer.types.includes('Files')) e.preventDefault();
      }}
      onDrop={(e) => {
        const file = e.dataTransfer.files?.[0];
        if (!file) return;
        const lower = file.name.toLowerCase();
        if (lower.endsWith('.zip')) {
          e.preventDefault();
          handleImportZipFile(file);
        } else if (lower.endsWith('.xml')) {
          e.preventDefault();
          handleImportXmlFile(file);
        }
      }}
    >
      <TopToolbar
        calcTimeMs={calcTimeMs}
        esiSession={esiSession}
        cloudSession={cloudSession}
        onOpenOlderSde={() => {
          setOlderSdeTarget('fit');
          setOlderSdeError(null);
          setShowOlderSdeModal(true);
        }}
        onOpenImport={() => setShowImportModal(true)}
        onOpenCompareFits={() => {
          setCompareForcedLeftBuild(null);
          setCompareForcedRightBuild(null);
          setShowCompareFitsModal(true);
        }}
        onOpenGraphs={() => setShowGraphsModal(true)}
        onOpenLocalEsi={() => setShowLocalEsiModal(true)}
        onOpenCloudSync={() => setShowCloudSyncModal(true)}
        onExportZip={handleExportZip}
        onImportZipFile={handleImportZipFile}
        onImportXmlFile={handleImportXmlFile}
      />

      {/* Mobile Persistent Pinned Vitals Header (< 1024px) */}
      {stats && (
        <div className="mobile-vitals-bar" aria-label="Pinned Ship Vitals">
          <div className="vital-bars">
            <div className="vital-mini">
              <span className="muted">CPU</span>
              <div className="bar-track">
                <div
                  className={`bar-fill ${cpuPct > 100 ? 'fill-danger' : 'fill-ok'}`}
                  style={{ width: `${Math.min(100, cpuPct)}%` }}
                />
              </div>
            </div>
            <div className="vital-mini">
              <span className="muted">PG</span>
              <div className="bar-track">
                <div
                  className={`bar-fill ${pgPct > 100 ? 'fill-danger' : 'fill-ok'}`}
                  style={{ width: `${Math.min(100, pgPct)}%` }}
                />
              </div>
            </div>
          </div>
          <div className="vital-nums mono">
            <span>{stats.offense.total_dps.toFixed(0)} DPS</span>
            <span>{(stats.defense.total_ehp / 1000).toFixed(1)}k EHP</span>
            <span className={stats.capacitor.stable ? 'text-good' : 'text-warn'}>
              {stats.capacitor.stable
                ? `${Math.round(stats.capacitor.stable_fraction * 100)}%`
                : `${Math.round(stats.capacitor.time_to_empty_s ?? 0)}s`}
            </span>
          </div>
        </div>
      )}

      {/* Main 3-Pane Workspace (Desktop) / Tabbed Single-Pane (Mobile) */}
      <div className={`workspace mobile-tab-${mobileTab}`}>
        <div className="pane-slot pane-slot-left" style={{ width: leftWidth }}>
          <LeftPane
            activeTab={leftTab}
            onChangeTab={setLeftTab}
            library={library}
            activeFitId={activeFitId}
            ships={ships}
            marketTree={marketTree}
            marketItems={marketItems}
            listItemsInMarketGroup={(mgId) =>
              engine ? (engine.list_items_in_market_group(mgId) as ItemSummary[]) : []
            }
            searchQuery={searchQuery}
            slotFilter={slotFilter}
            searchInputRef={searchInputRef}
            onSearchQueryChange={setSearchQuery}
            onSlotFilterChange={setSlotFilter}
            onSelectFit={(id) => {
              openFitInTab(id);
            }}
            onCreateFitForShip={(ship) => {
              const newFit: FitState = {
                id: makeId(),
                name: `New ${ship.name}`,
                ship_type_id: ship.type_id,
                folder: 'Custom',
                tags: [],
                modules: [],
                drones: [],
                implants: [],
                boosters: [],
                cargo: [],
                skills: { name: 'All V', default_level: 5 },
                damage_profile: { em: 0.25, thermal: 0.25, kinetic: 0.25, explosive: 0.25 },
              };
              setLibrary((prev) => ({
                ...prev,
                folders: Array.from(new Set([...prev.folders, 'Custom'])),
                fits: [newFit, ...prev.fits],
              }));
              openFitInTab(newFit.id);
              showToast(`Created fit for ${ship.name} in new tab`);
            }}
            onDuplicateFit={(fit) => {
              const dup: FitState = {
                ...structuredClone(fit),
                id: makeId(),
                name: `${fit.name} (Copy)`,
              };
              setLibrary((prev) => ({ ...prev, fits: [dup, ...prev.fits] }));
              openFitInTab(dup.id);
            }}
            onDeleteFit={(fitId) => {
              setLibrary((prev) => {
                const nextFits = prev.fits
                  .filter((f) => f.id !== fitId)
                  .map((f) => ({
                    ...f,
                    projected_fits: f.projected_fits?.filter((p) => p.fit_id !== fitId),
                    command_fits: f.command_fits?.filter((c) => c.fit_id !== fitId),
                  }));
                return { ...prev, fits: nextFits };
              });
              closeFitTab(fitId);
            }}
            onAddItemToFit={handleAddItemToFit}
            getShipName={getShipName}
          />
        </div>

        <div className="splitter" onMouseDown={startDragLeft} role="separator" aria-orientation="vertical" />

        <div className="pane-slot pane-slot-center">
          <CenterPane
            fit={activeFit}
            stats={stats}
            openFits={openFits}
            activeFitId={activeFitId}
            manifest={effectiveManifest}
            activeBuild={activeBuild}
            sdeBusy={sdeBusy}
            cachedSdeBuilds={cachedSdeBuilds}
            savedSkillProfiles={savedSkillProfiles}
            onRenameFit={(name) => updateActiveFit((f) => ({ ...f, name }))}
            onChangeSkillProfile={(profile) => updateActiveFit((f) => ({ ...f, skills: profile }))}
            onSelectFitSdeBuild={handleSelectFitSdeBuild}
            onOpenOlderSde={() => {
              setOlderSdeTarget('fit');
              setOlderSdeError(null);
              setShowOlderSdeModal(true);
            }}
            onCopyEft={handleCopyEft}
            onOpenShare={handleOpenShare}
            onSelectFitTab={openFitInTab}
            onCloseFitTab={closeFitTab}
            onCloseOtherTabs={closeOtherTabs}
            onDuplicateFitTab={(fit) => {
              const dup: FitState = {
                ...structuredClone(fit),
                id: makeId(),
                name: `${fit.name} (Copy)`,
              };
              setLibrary((prev) => ({ ...prev, fits: [dup, ...prev.fits] }));
              openFitInTab(dup.id);
              showToast(`Duplicated "${fit.name}" in new tab`);
            }}
            onNewFitTab={() => {
              setLeftTab('ships');
              setMobileTab('browse');
              showToast('Choose a hull in Ships to open a new fit tab');
            }}
            getShipName={getShipName}
            selectedModuleIndices={selectedModuleIndices}
            onSelectModules={setSelectedModuleIndices}
            onCycleModuleState={handleCycleModuleState}
            onSetModulesState={handleSetModulesState}
            onChangeModulesCharge={handleChangeModulesCharge}
            onChangeSpoolFactor={(idx, factor) =>
              updateActiveFit((fit) => ({
                ...fit,
                modules: fit.modules.map((m, i) =>
                  i === idx ? { ...m, spool_factor: factor } : m,
                ),
              }))
            }
            onUpdateRah={(idx, rahResists, autoAdapt) =>
              updateActiveFit((fit) => ({
                ...fit,
                modules: fit.modules.map((m, i) =>
                  i === idx
                    ? { ...m, rah_resists: rahResists, rah_auto_adapt: autoAdapt }
                    : m,
                ),
              }))
            }
            onSwapModulesVariant={handleSwapModulesVariant}
            onDuplicateModule={handleDuplicateModule}
            onFillWithModule={handleFillWithModule}
            onRemoveModules={handleRemoveModules}
            onBrowseSlotInMarket={(slot: SlotType) => {
              setLeftTab('market');
              setSearchQuery('');
              setSlotFilter(slot);
              setMobileTab('browse');
              setTimeout(() => searchInputRef.current?.focus(), 0);
            }}
            onOpenMutateModal={(idx) => setMutateModuleIndex(idx)}
            onDropItem={handleAddItemToFit}
            getItemInfo={getItemInfo}
            getMetaVariants={getMetaVariants}
            getVariantDiffs={getVariantDiffs}
            previewVariantSwap={previewVariantSwap}
            getCompatibleCharges={getCompatibleCharges}
            getGroupedCharges={getGroupedCharges}
            getPrice={getPrice}
            additions={{
              activeTab: additionsTab,
              onChangeTab: setAdditionsTab,
              libraryFits: library.fits,
              implantSets,
              getShipName,
              onOpenFitInTab: openFitInTab,
              onToggleDroneStackActive: (idx) => {
                const maxActive = stats?.drones.max_active_drones ?? 5;
                updateActiveFit((fit) => {
                  const target = fit.drones[idx];
                  if (!target) return fit;
                  if (target.active_count > 0) {
                    return {
                      ...fit,
                      drones: fit.drones.map((d, i) => (i === idx ? { ...d, active_count: 0 } : d)),
                    };
                  }
                  const otherActive = fit.drones.reduce(
                    (acc, d, i) => (i === idx ? acc : acc + d.active_count),
                    0,
                  );
                  const remaining = Math.max(0, maxActive - otherActive);
                  if (remaining > 0) {
                    const nextAct = Math.min(target.quantity, remaining);
                    return {
                      ...fit,
                      drones: fit.drones.map((d, i) =>
                        i === idx ? { ...d, active_count: nextAct } : d,
                      ),
                    };
                  }
                  // Flight is full with another stack — swap to this stack in one click
                  const nextAct = Math.min(target.quantity, maxActive);
                  return {
                    ...fit,
                    drones: fit.drones.map((d, i) =>
                      i === idx ? { ...d, active_count: nextAct } : { ...d, active_count: 0 },
                    ),
                  };
                });
              },
              onUpdateDroneActive: (idx, diff) =>
                updateActiveFit((fit) => ({
                  ...fit,
                  drones: fit.drones.map((d, i) =>
                    i === idx
                      ? {
                          ...d,
                          active_count: Math.max(0, Math.min(d.quantity, d.active_count + diff)),
                        }
                      : d,
                  ),
                })),
              onUpdateDroneQty: (idx, diff) =>
                updateActiveFit((fit) => ({
                  ...fit,
                  drones: fit.drones
                    .map((d, i) => {
                      if (i !== idx) return d;
                      const nextQty = d.quantity + diff;
                      if (nextQty <= 0) return null;
                      return {
                        ...d,
                        quantity: nextQty,
                        active_count: Math.min(nextQty, d.active_count),
                      };
                    })
                    .filter((d): d is NonNullable<typeof d> => d !== null),
                })),
              onSwapDroneVariant: (idx, newTypeId) =>
                updateActiveFit((fit) => ({
                  ...fit,
                  drones: fit.drones.map((d, i) => (i === idx ? { ...d, type_id: newTypeId } : d)),
                })),
              onDuplicateDrone: (idx) =>
                updateActiveFit((fit) => {
                  const src = fit.drones[idx];
                  if (!src) return fit;
                  const next = [...fit.drones];
                  next.splice(idx + 1, 0, { ...src, active_count: 0 });
                  return { ...fit, drones: next };
                }),
              onRemoveDrone: (idx) =>
                updateActiveFit((fit) => ({
                  ...fit,
                  drones: fit.drones.filter((_, i) => i !== idx),
                })),
              onUpdateFighterActive: (idx, diff) =>
                updateActiveFit((fit) => ({
                  ...fit,
                  fighters: (fit.fighters ?? []).map((f, i) =>
                    i === idx
                      ? {
                          ...f,
                          active_count: Math.max(0, Math.min(f.quantity, f.active_count + diff)),
                        }
                      : f,
                  ),
                })),
              onUpdateFighterQty: (idx, diff) =>
                updateActiveFit((fit) => ({
                  ...fit,
                  fighters: (fit.fighters ?? [])
                    .map((f, i) => {
                      if (i !== idx) return f;
                      const nextQty = f.quantity + diff;
                      if (nextQty <= 0) return null;
                      return {
                        ...f,
                        quantity: nextQty,
                        active_count: Math.min(nextQty, f.active_count),
                      };
                    })
                    .filter((f): f is NonNullable<typeof f> => f !== null),
                })),
              onRemoveFighter: (idx) =>
                updateActiveFit((fit) => ({
                  ...fit,
                  fighters: (fit.fighters ?? []).filter((_, i) => i !== idx),
                })),
              onAddCargoItem: handleAddCargoItem,
              onUpdateCargoQty: (idx, qty) =>
                updateActiveFit((fit) => ({
                  ...fit,
                  cargo: fit.cargo.map((c, i) => (i === idx ? { ...c, quantity: qty } : c)),
                })),
              onRemoveCargo: (idx) =>
                updateActiveFit((fit) => ({
                  ...fit,
                  cargo: fit.cargo.filter((_, i) => i !== idx),
                })),
              onToggleImplant: (idx) =>
                updateActiveFit((fit) => ({
                  ...fit,
                  implants: fit.implants.map((imp, i) =>
                    i === idx ? { ...imp, active: !imp.active } : imp,
                  ),
                })),
              onSwapImplantVariant: (idx, newTypeId) =>
                updateActiveFit((fit) => ({
                  ...fit,
                  implants: fit.implants.map((imp, i) =>
                    i === idx ? { ...imp, type_id: newTypeId } : imp,
                  ),
                })),
              onApplyImplantSet: (family, grade, implantTypeIds) => {
                const newSlots = new Set<number>();
                for (const tid of implantTypeIds) {
                  const slot = getItemInfo(tid)?.implant_slot;
                  if (slot != null) newSlots.add(slot);
                }
                updateActiveFit((fit) => {
                  const kept = fit.implants.filter((imp) => {
                    const slot = getItemInfo(imp.type_id)?.implant_slot;
                    return slot == null || !newSlots.has(slot);
                  });
                  const added = implantTypeIds.map((type_id) => ({ type_id, active: true }));
                  const combined = [...kept, ...added].sort((a, b) => {
                    const sa = getItemInfo(a.type_id)?.implant_slot ?? 99;
                    const sb = getItemInfo(b.type_id)?.implant_slot ?? 99;
                    return sa - sb;
                  });
                  return { ...fit, implants: combined };
                });
                showToast(`Plugged in ${grade} ${family} set (${implantTypeIds.length} implants)`);
              },
              onClearImplants: () =>
                updateActiveFit((fit) => ({
                  ...fit,
                  implants: [],
                })),
              onRemoveImplant: (idx) =>
                updateActiveFit((fit) => ({
                  ...fit,
                  implants: fit.implants.filter((_, i) => i !== idx),
                })),
              onToggleBooster: (idx) =>
                updateActiveFit((fit) => ({
                  ...fit,
                  boosters: fit.boosters.map((b, i) =>
                    i === idx ? { ...b, active: !b.active } : b,
                  ),
                })),
              onRemoveBooster: (idx) =>
                updateActiveFit((fit) => ({
                  ...fit,
                  boosters: fit.boosters.filter((_, i) => i !== idx),
                })),
              onAddProjectedFit: handleAddProjectedFit,
              onToggleProjectedFit: (idx) =>
                updateActiveFit((fit) => ({
                  ...fit,
                  projected_fits: (fit.projected_fits ?? []).map((p, i) =>
                    i === idx ? { ...p, active: !p.active } : p,
                  ),
                })),
              onUpdateProjectedFitCount: (idx, diff) =>
                updateActiveFit((fit) => ({
                  ...fit,
                  projected_fits: (fit.projected_fits ?? []).map((p, i) =>
                    i === idx ? { ...p, count: Math.max(1, Math.min(20, p.count + diff)) } : p,
                  ),
                })),
              onRemoveProjectedFit: (idx) =>
                updateActiveFit((fit) => ({
                  ...fit,
                  projected_fits: (fit.projected_fits ?? []).filter((_, i) => i !== idx),
                })),
              onClearProjected: () =>
                updateActiveFit((fit) => ({
                  ...fit,
                  projected_fits: [],
                  projected: [],
                })),
              onToggleProjected: (idx) =>
                updateActiveFit((fit) => ({
                  ...fit,
                  projected: (fit.projected ?? []).map((p, i) =>
                    i === idx ? { ...p, active: !p.active } : p,
                  ),
                })),
              onUpdateProjectedCount: (idx, diff) =>
                updateActiveFit((fit) => ({
                  ...fit,
                  projected: (fit.projected ?? []).map((p, i) =>
                    i === idx ? { ...p, count: Math.max(1, Math.min(20, p.count + diff)) } : p,
                  ),
                })),
              onChangeProjectedCharge: (idx, chargeId) =>
                updateActiveFit((fit) => ({
                  ...fit,
                  projected: (fit.projected ?? []).map((p, i) =>
                    i === idx ? { ...p, charge_type_id: chargeId } : p,
                  ),
                })),
              onRemoveProjected: (idx) =>
                updateActiveFit((fit) => ({
                  ...fit,
                  projected: (fit.projected ?? []).filter((_, i) => i !== idx),
                })),
              onAddCommandFit: handleAddCommandFit,
              onToggleCommandFit: (idx) =>
                updateActiveFit((fit) => ({
                  ...fit,
                  command_fits: (fit.command_fits ?? []).map((c, i) =>
                    i === idx ? { ...c, active: !c.active } : c,
                  ),
                })),
              onRemoveCommandFit: (idx) =>
                updateActiveFit((fit) => ({
                  ...fit,
                  command_fits: (fit.command_fits ?? []).filter((_, i) => i !== idx),
                })),
              onClearCommand: () =>
                updateActiveFit((fit) => ({
                  ...fit,
                  command_fits: [],
                  command_bursts: [],
                })),
              onToggleCommandBurst: (idx) =>
                updateActiveFit((fit) => ({
                  ...fit,
                  command_bursts: (fit.command_bursts ?? []).map((c, i) =>
                    i === idx ? { ...c, active: !c.active } : c,
                  ),
                })),
              onChangeCommandCharge: (idx, chargeId) =>
                updateActiveFit((fit) => ({
                  ...fit,
                  command_bursts: (fit.command_bursts ?? []).map((c, i) =>
                    i === idx ? { ...c, charge_type_id: chargeId } : c,
                  ),
                })),
              onRemoveCommandBurst: (idx) =>
                updateActiveFit((fit) => ({
                  ...fit,
                  command_bursts: (fit.command_bursts ?? []).filter((_, i) => i !== idx),
                })),
              onChangeNotes: (text) => updateActiveFit((fit) => ({ ...fit, notes: text })),
              onDropItemToAdditions: handleDropItemToAdditions,
              searchItems: (q) => (engine ? (engine.search_items(q, undefined, 12) as ItemSummary[]) : []),
            }}
          />
        </div>

        <div className="splitter" onMouseDown={startDragRight} role="separator" aria-orientation="vertical" />

        <div className="pane-slot pane-slot-right" style={{ width: rightWidth }}>
          <RightPane
            fit={activeFit}
            stats={stats}
            delta={null}
            damageProfile={
              activeFit?.damage_profile ?? { em: 0.25, thermal: 0.25, kinetic: 0.25, explosive: 0.25 }
            }
            onChangeDamageProfile={(profile: DamageProfile) =>
              updateActiveFit((fit) => ({ ...fit, damage_profile: profile }))
            }
            getPrice={getPrice}
          />
        </div>
      </div>

      {/* Mobile Bottom Tab Bar (< 1024px) */}
      <nav className="mobile-bottom-nav" aria-label="Workspace Tabs">
        <button
          type="button"
          className={mobileTab === 'browse' ? 'active' : ''}
          onClick={() => setMobileTab('browse')}
        >
          Browse
        </button>
        <button
          type="button"
          className={mobileTab === 'fit' ? 'active' : ''}
          onClick={() => setMobileTab('fit')}
        >
          Fit
        </button>
        <button
          type="button"
          className={mobileTab === 'stats' ? 'active' : ''}
          onClick={() => setMobileTab('stats')}
        >
          Stats
        </button>
      </nav>

      {/* Modals */}
      {showImportModal && (
        <ImportFitModal
          onClose={() => setShowImportModal(false)}
          onImportText={handleImportText}
        />
      )}

      {showCompareFitsModal && (
        <CompareFitsModal
          fits={library.fits}
          initialLeftId={activeFitId}
          manifest={effectiveManifest}
          activeBuild={activeBuild}
          cachedSdeBuilds={cachedSdeBuilds}
          forcedLeftBuild={compareForcedLeftBuild}
          forcedRightBuild={compareForcedRightBuild}
          loadEngineForBuild={loadEngineForBuild}
          calculateFitWithEngine={calculateFitWithEngine}
          getShipName={getShipName}
          getItemName={(typeId) => getItemInfo(typeId)?.name ?? null}
          getPrice={getPrice}
          onOpenOlderSdeForSide={(side) => {
            setOlderSdeTarget(side === 'left' ? 'compare-left' : 'compare-right');
            setOlderSdeError(null);
            setShowOlderSdeModal(true);
          }}
          onClose={() => setShowCompareFitsModal(false)}
        />
      )}

      {showGraphsModal && (
        <FitGraphsModal
          fits={library.fits}
          activeFitId={activeFitId}
          getShipName={getShipName}
          calculateFitStats={(f) => (engine ? calculateFitWithEngine(engine, f) : null)}
          computeGraphs={computeFitGraphs}
          onClose={() => setShowGraphsModal(false)}
        />
      )}

      {showLocalEsiModal && (
        <LocalEsiModal
          session={esiSession}
          eveClientId={EVE_CLIENT_ID}
          onSyncSkills={handleEsiSyncSkills}
          onSyncImplants={handleEsiSyncImplants}
          onImportFittings={handleEsiImportFittings}
          onDisconnect={handleEsiDisconnect}
          onClose={() => setShowLocalEsiModal(false)}
        />
      )}

      {showOlderSdeModal && (
        <OlderSdeModal
          catalog={historicalCatalog}
          prebuiltBuilds={manifest?.builds ?? []}
          customBuilds={customSdeEntries}
          activeBuild={activeBuild}
          busyEntryId={olderSdeBusyId}
          progress={olderSdeProgress}
          error={olderSdeError}
          onInstallEntry={handleInstallOlderSde}
          onSelectBuild={handleSelectFitSdeBuild}
          onRemoveCustomBuild={handleRemoveCustomSde}
          onClose={() => setShowOlderSdeModal(false)}
        />
      )}

      {showCloudSyncModal && (
        <CloudSyncModal
          config={cloudConfig}
          identitySession={cloudSession}
          eveClientId={EVE_CLIENT_ID}
          onPull={handleCloudPull}
          onPush={handleCloudPush}
          onDisconnect={handleCloudDisconnect}
          onClose={() => setShowCloudSyncModal(false)}
        />
      )}

      {shareModalData && (
        <ShareFitModal
          shareResult={shareModalData.result}
          fullUrl={shareModalData.fullUrl}
          onCopyUrl={() => navigator.clipboard?.writeText(shareModalData.fullUrl).catch(() => {})}
          onCopyEft={handleCopyEft}
          onCopyDna={handleCopyDna}
          onClose={() => setShareModalData(null)}
        />
      )}

      {zipImportData && (
        <ZipImportModal
          result={zipImportData}
          onConfirm={handleConfirmZipImport}
          onClose={() => setZipImportData(null)}
        />
      )}

      {mutateModuleIndex !== null && activeFit && activeFit.modules[mutateModuleIndex] && (
        <MutateModuleModal
          moduleName={
            getItemInfo(activeFit.modules[mutateModuleIndex].type_id)?.name ??
            `Module #${activeFit.modules[mutateModuleIndex].type_id}`
          }
          module={activeFit.modules[mutateModuleIndex]}
          baseAttrs={
            (engine.get_base_attributes(activeFit.modules[mutateModuleIndex].type_id) as Record<
              string,
              number
            >) ?? {}
          }
          onSave={(overrides) =>
            updateActiveFit((fit) => ({
              ...fit,
              modules: fit.modules.map((m, i) =>
                i === mutateModuleIndex ? { ...m, mutaplasmid_overrides: overrides } : m,
              ),
            }))
          }
          onClose={() => setMutateModuleIndex(null)}
        />
      )}

      {toast && (
        <div className="toast-banner" role="status">
          {toast}
        </div>
      )}
    </div>
  );
}

export default App;
