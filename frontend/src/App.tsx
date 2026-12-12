import { useEffect, useState } from 'react'
import {
  Activity,
  Archive,
  Copy,
  Database,
  Gauge,
  Languages,
  Minimize2,
  Moon,
  Play,
  Plug,
  Power,
  RefreshCw,
  Scissors,
  Search,
  Sparkles,
  Sun,
  Terminal,
  X,
} from 'lucide-react'
import { invoke } from './tauriApi'
import { I18N, type Lang } from './i18n'

type TabId = 'dashboard' | 'mcp' | 'archive' | 'lab'

interface SavingsSummary {
  total_events: number
  total_original_bytes: number
  total_compressed_bytes: number
  total_original_tokens: number
  total_compressed_tokens: number
  saved_tokens: number
  saved_ratio: number
  estimated_usd_saved: number
}

interface BenchCaseResult {
  name: string
  original_bytes: number
  compressed_bytes: number
  saved_percent: number
  elapsed_us: number
}

interface BenchReport {
  cases: BenchCaseResult[]
  total_original_bytes: number
  total_compressed_bytes: number
  total_saved_percent: number
}

interface DiscoveredMcpServer {
  name: string
  command: string
  args: string[]
  wrapped_by_tokencut: boolean
}

interface DiscoveredMcpFile {
  client_name: string
  config_path: string
  servers: DiscoveredMcpServer[]
}

interface AgentIntegrationStatus {
  id: string
  name: string
  mechanism: string
  target_path: string
  installed: boolean
}

interface ArchiveEvent {
  id: number
  source: string
  kind: string
  original_bytes: number
  compressed_bytes: number
  saved_tokens: number
  created_at: number
}

interface SearchHit {
  chunk_id: number
  source: string
  snippet: string
}

interface LabResult {
  kind: string
  was_compressed: boolean
  original_bytes: number
  compressed_bytes: number
  saved_ratio: number
  output: string
  chunk_id: number
}

function fmtBytes(b: number): string {
  if (b >= 1024 * 1024) return `${(b / (1024 * 1024)).toFixed(2)} MB`
  if (b >= 1024) return `${(b / 1024).toFixed(1)} KB`
  return `${b} B`
}

export default function App() {
  const [tab, setTab] = useState<TabId>('dashboard')
  const [dark, setDark] = useState<boolean>(() => {
    try {
      return localStorage.getItem('tc_theme') === 'dark'
    } catch {
      return false
    }
  })
  const [lang, setLang] = useState<Lang>(() => {
    try {
      return localStorage.getItem('tc_lang') === 'en' ? 'en' : 'zh'
    } catch {
      return 'zh'
    }
  })
  const t = I18N[lang]
  const [toast, setToast] = useState<{ msg: string; kind: 'ok' | 'err' | 'info' } | null>(null)
  const [busy, setBusy] = useState(false)

  const [stats, setStats] = useState<SavingsSummary | null>(null)
  const [exePath, setExePath] = useState('tokencut.exe')
  const [autoStart, setAutoStart] = useState(false)
  const [bench, setBench] = useState<BenchReport | null>(null)
  const [mcpFiles, setMcpFiles] = useState<DiscoveredMcpFile[]>([])
  const [agentIntegrations, setAgentIntegrations] = useState<AgentIntegrationStatus[]>([])

  const [events, setEvents] = useState<ArchiveEvent[]>([])
  const [searchKw, setSearchKw] = useState('')
  const [hits, setHits] = useState<SearchHit[]>([])
  const [chunkPreview, setChunkPreview] = useState<{ id: number; text: string } | null>(null)

  const [labMode, setLabMode] = useState<'text' | 'cmd'>('text')
  const [labInput, setLabInput] = useState(
    JSON.stringify(
      Array.from({ length: 40 }, (_, i) => ({
        id: i + 1,
        status: 'open',
        title: `Issue #${i + 1}: Optimize context compression pipeline`,
        body: 'Detailed logs and stack trace metadata repeated across workers. '.repeat(6),
      })),
      null,
      2,
    ),
  )
  const [labCmd, setLabCmd] = useState('cargo --version')
  const [labRes, setLabRes] = useState<LabResult | null>(null)

  const notify = (msg: string, kind: 'ok' | 'err' | 'info' = 'info') => {
    setToast({ msg, kind })
    setTimeout(() => setToast(null), 3500)
  }

  const runAction = async (label: string, fn: () => Promise<void>) => {
    setBusy(true)
    try {
      await fn()
    } catch (e) {
      notify(`${label}失败: ${String(e)}`, 'err')
    } finally {
      setBusy(false)
    }
  }

  useEffect(() => {
    document.documentElement.classList.toggle('dark', dark)
    try {
      localStorage.setItem('tc_theme', dark ? 'dark' : 'light')
    } catch {
      // ignore
    }
  }, [dark])

  useEffect(() => {
    try {
      localStorage.setItem('tc_lang', lang)
    } catch {
      // ignore
    }
  }, [lang])

  const loadStatsAndExe = async () => {
    const [s, p] = await Promise.all([
      invoke<SavingsSummary>('gui_get_stats'),
      invoke<string>('gui_get_exe_path'),
    ])
    setStats(s)
    setExePath(p)
  }

  useEffect(() => {
    void loadStatsAndExe().catch((e) => notify(String(e), 'err'))
    void invoke<boolean>('gui_get_autostart').then(setAutoStart).catch(() => {})
  }, [])

  const toggleAutoStart = async () => {
    await runAction('开机自启设置', async () => {
      const next = await invoke<boolean>('gui_set_autostart', { enable: !autoStart })
      setAutoStart(next)
      notify(next ? t.autoStartEnabledToast : t.autoStartDisabledToast, 'ok')
    })
  }

  useEffect(() => {
    if (tab === 'mcp') {
      void invoke<DiscoveredMcpFile[]>('gui_discover_mcp').then(setMcpFiles).catch(() => {})
      void invoke<AgentIntegrationStatus[]>('gui_list_agent_integrations').then(setAgentIntegrations).catch(() => {})
    } else if (tab === 'archive') {
      void invoke<ArchiveEvent[]>('gui_list_events', { limit: 40 }).then(setEvents).catch(() => {})
      void loadStatsAndExe().catch(() => {})
    } else if (tab === 'dashboard') {
      void loadStatsAndExe().catch(() => {})
    }
  }, [tab])

  const copyText = async (text: string, label = '已复制到剪贴板') => {
    try {
      await navigator.clipboard.writeText(text)
      notify(label, 'ok')
    } catch {
      notify('复制失败，请手动选中复制', 'err')
    }
  }

  const navItems: { id: TabId; label: string; icon: typeof Gauge }[] = [
    { id: 'dashboard', label: t.nav.dashboard, icon: Gauge },
    { id: 'mcp', label: t.nav.mcp, icon: Plug },
    { id: 'archive', label: t.nav.archive, icon: Archive },
    { id: 'lab', label: t.nav.lab, icon: Terminal },
  ]

  const sampleSnippet = JSON.stringify(
    {
      mcpServers: {
        github: {
          command: exePath,
          args: ['proxy', '--', 'npx', '-y', '@modelcontextprotocol/server-github'],
        },
      },
    },
    null,
    2,
  )

  return (
    <div className="flex flex-col h-screen bg-[var(--canvas)] text-[var(--text-primary)]">
      {/* Custom Titlebar */}
      <header
        data-tauri-drag-region
        className="h-10 flex items-center justify-between px-4 bg-[var(--surface-nav)] border-b border-[var(--border-subtle)] shrink-0"
      >
        <div className="flex items-center gap-2 text-xs font-semibold" data-tauri-drag-region>
          <Scissors className="w-4 h-4 text-[var(--accent)]" />
          <span>tokencut</span>
          <span className="px-2 py-0.5 rounded-full text-[11px] bg-[var(--accent-soft)] text-[var(--accent)]">
            {t.badge}
          </span>
          {stats && stats.saved_tokens > 0 && (
            <span className="px-2 py-0.5 rounded-full text-[11px] bg-[var(--surface-card)] border border-[var(--border-subtle)] text-[var(--text-secondary)]">
              {t.savedBadgePrefix} {stats.saved_tokens.toLocaleString()} tokens (${stats.estimated_usd_saved.toFixed(4)})
            </span>
          )}
        </div>

        <div className="flex items-center gap-1.5">
          <button
            onClick={() => void toggleAutoStart()}
            disabled={busy}
            className={`px-2 py-1 rounded-lg text-[11px] font-semibold flex items-center gap-1 cursor-pointer border transition-colors ${
              autoStart
                ? 'bg-emerald-500/12 border-emerald-500/35 text-emerald-600'
                : 'hover:bg-[var(--surface-elevated)] border-transparent text-[var(--text-secondary)]'
            }`}
            title={t.autoStartTitle}
          >
            <Power className="w-3.5 h-3.5" /> {autoStart ? t.autoStartOn : t.autoStartOff}
          </button>
          <button
            onClick={() => setLang(lang === 'zh' ? 'en' : 'zh')}
            className="px-2 py-1 rounded-lg hover:bg-[var(--surface-elevated)] text-[var(--text-secondary)] text-[11px] font-semibold flex items-center gap-1 cursor-pointer"
            title={t.switchLangTitle}
          >
            <Languages className="w-3.5 h-3.5" /> {t.switchLang}
          </button>
          <button
            onClick={() => setDark(!dark)}
            className="p-1.5 rounded-lg hover:bg-[var(--surface-elevated)] text-[var(--text-secondary)] cursor-pointer"
            title="切换亮色 / 暗色主题"
          >
            {dark ? <Sun className="w-3.5 h-3.5" /> : <Moon className="w-3.5 h-3.5" />}
          </button>
          <button
            onClick={() => void invoke('gui_window_minimize').catch((e) => notify(String(e), 'err'))}
            className="p-1.5 rounded-lg hover:bg-[var(--surface-elevated)] text-[var(--text-secondary)] cursor-pointer"
            title={t.minimizeTitle}
          >
            <Minimize2 className="w-3.5 h-3.5" />
          </button>
          <button
            onClick={() => void invoke('gui_window_hide').catch((e) => notify(String(e), 'err'))}
            className="p-1.5 rounded-lg hover:bg-red-500/15 text-[var(--text-secondary)] cursor-pointer"
            title={t.hideTrayTitle}
          >
            <X className="w-3.5 h-3.5" />
          </button>
        </div>
      </header>

      {toast && (
        <div
          className={`mx-4 mt-2 px-3 py-2 rounded-xl text-xs font-medium border ${
            toast.kind === 'err'
              ? 'bg-red-500/12 border-red-500/35 text-red-500'
              : toast.kind === 'ok'
                ? 'bg-emerald-500/12 border-emerald-500/35 text-emerald-600'
                : 'bg-[var(--surface-card)] border-[var(--border-strong)]'
          }`}
        >
          {toast.msg}
        </div>
      )}

      <div className="flex flex-1 min-h-0">
        {/* Sidebar */}
        <aside className="w-52 shrink-0 bg-[var(--surface-nav)] border-r border-[var(--border-subtle)] p-3 flex flex-col gap-1">
          {navItems.map((item) => {
            const Icon = item.icon
            const active = tab === item.id
            return (
              <button
                key={item.id}
                onClick={() => setTab(item.id)}
                className={`flex items-center gap-2.5 px-3 py-2.5 rounded-xl text-xs font-medium transition cursor-pointer ${
                  active
                    ? 'bg-[var(--accent-soft)] text-[var(--accent)] font-semibold'
                    : 'text-[var(--text-secondary)] hover:bg-[var(--surface-card)]'
                }`}
              >
                <Icon className="w-4 h-4" />
                <span>{item.label}</span>
              </button>
            )
          })}
          <div className="mt-auto p-3 rounded-xl bg-[var(--surface-card)] border border-[var(--border-subtle)] space-y-1 text-[11px] text-[var(--text-secondary)]">
            <div className="font-semibold text-[var(--text-primary)] flex items-center gap-1">
              <Database className="w-3.5 h-3.5 text-[var(--accent)]" /> {t.sidebarFooterTitle}
            </div>
            <div>{t.sidebarFooterSub}</div>
          </div>
        </aside>

        {/* Main Workspace */}
        <main className="flex-1 overflow-y-auto p-5 space-y-4">
          {tab === 'dashboard' && (
            <div className="max-w-5xl mx-auto space-y-4">
              {/* 4 Metric Cards */}
              <div className="grid grid-cols-4 gap-3">
                <div className="p-4 rounded-2xl bg-[var(--surface-card)] border border-[var(--border-subtle)] space-y-1">
                  <div className="text-xs text-[var(--text-secondary)]">{t.cards.savedTokens}</div>
                  <div className="text-2xl font-bold text-[var(--accent)]">
                    {(stats?.saved_tokens ?? 0).toLocaleString()}
                  </div>
                  <div className="text-[11px] text-[var(--text-muted)]">
                    {fmtBytes(stats?.total_original_bytes ?? 0)} → {fmtBytes(stats?.total_compressed_bytes ?? 0)}
                  </div>
                </div>
                <div className="p-4 rounded-2xl bg-[var(--surface-card)] border border-[var(--border-subtle)] space-y-1">
                  <div className="text-xs text-[var(--text-secondary)]">{t.cards.avgRatio}</div>
                  <div className="text-2xl font-bold">
                    {((stats?.saved_ratio ?? 0) * 100).toFixed(1)}%
                  </div>
                  <div className="text-[11px] text-[var(--text-muted)]">{t.cards.avgRatioSub}</div>
                </div>
                <div className="p-4 rounded-2xl bg-[var(--surface-card)] border border-[var(--border-subtle)] space-y-1">
                  <div className="text-xs text-[var(--text-secondary)]">{t.cards.usdSaved}</div>
                  <div className="text-2xl font-bold">${(stats?.estimated_usd_saved ?? 0).toFixed(4)}</div>
                  <div className="text-[11px] text-[var(--text-muted)]">{t.cards.usdSavedSub}</div>
                </div>
                <div className="p-4 rounded-2xl bg-[var(--surface-card)] border border-[var(--border-subtle)] space-y-1">
                  <div className="text-xs text-[var(--text-secondary)]">{t.cards.events}</div>
                  <div className="text-2xl font-bold">{stats?.total_events ?? 0}</div>
                  <div className="text-[11px] text-[var(--text-muted)]">{t.cards.eventsSub}</div>
                </div>
              </div>

              {/* Benchmark Card */}
              <div className="p-5 rounded-2xl bg-[var(--surface-card)] border border-[var(--border-subtle)] space-y-4">
                <div className="flex items-center justify-between">
                  <div>
                    <div className="text-sm font-semibold flex items-center gap-2">
                      <Activity className="w-4 h-4 text-[var(--accent)]" /> {t.bench.title}
                    </div>
                    <div className="text-xs text-[var(--text-secondary)] mt-0.5">
                      {t.bench.desc}
                    </div>
                  </div>
                  <button
                    disabled={busy}
                    onClick={() =>
                      runAction('Benchmark', async () => {
                        const r = await invoke<BenchReport>('gui_run_bench')
                        setBench(r)
                        notify(`${t.bench.total}: ${r.total_saved_percent.toFixed(1)}%`, 'ok')
                      })
                    }
                    className="px-4 py-2 rounded-xl bg-[var(--accent)] text-white text-xs font-semibold flex items-center gap-1.5 cursor-pointer"
                  >
                    <Play className="w-3.5 h-3.5" /> {busy ? t.bench.running : t.bench.btn}
                  </button>
                </div>

                {bench ? (
                  <div className="space-y-3">
                    {bench.cases.map((c) => (
                      <div key={c.name} className="p-3 rounded-xl bg-[var(--canvas)] border border-[var(--border-subtle)] space-y-1.5">
                        <div className="flex items-center justify-between text-xs">
                          <span className="font-semibold">{c.name}</span>
                          <span className="text-[var(--text-secondary)]">
                            {fmtBytes(c.original_bytes)} → <strong className="text-[var(--accent)]">{fmtBytes(c.compressed_bytes)}</strong> · {t.bench.saved}{' '}
                            <strong className="text-[var(--accent)]">{c.saved_percent.toFixed(1)}%</strong> · {t.bench.time} {c.elapsed_us} µs
                          </span>
                        </div>
                        <div className="h-2 rounded-full bg-[var(--surface-elevated)] overflow-hidden">
                          <div
                            className="h-full bg-[var(--accent)] rounded-full transition-all"
                            style={{ width: `${Math.min(100, c.saved_percent)}%` }}
                          />
                        </div>
                      </div>
                    ))}
                    <div className="text-xs font-semibold text-right text-[var(--accent)]">
                      {t.bench.total}: {fmtBytes(bench.total_original_bytes)} → {fmtBytes(bench.total_compressed_bytes)} ({bench.total_saved_percent.toFixed(1)}% {t.bench.overall})
                    </div>
                  </div>
                ) : (
                  <div className="p-8 rounded-xl bg-[var(--canvas)] text-center text-xs text-[var(--text-secondary)]">
                    {t.bench.empty}
                  </div>
                )}
              </div>
            </div>
          )}

          {tab === 'mcp' && (
            <div className="max-w-5xl mx-auto space-y-4">
              {/* 1-Click Background Skill & Hook Installer */}
              <div className="p-4 rounded-2xl bg-[var(--surface-card)] border border-[var(--border-subtle)] space-y-3">
                <div>
                  <div className="text-sm font-semibold">{t.mcp.agentsTitle}</div>
                  <div className="text-xs text-[var(--text-secondary)] mt-0.5">{t.mcp.agentsDesc}</div>
                </div>
                <div className="grid grid-cols-2 gap-3">
                  {agentIntegrations.map((ag) => (
                    <div key={ag.id} className="p-3 rounded-xl bg-[var(--canvas)] border border-[var(--border-subtle)] flex items-center justify-between gap-2">
                      <div className="min-w-0 flex-1">
                        <div className="text-xs font-semibold flex items-center gap-2">
                          <span>{ag.name}</span>
                          <span className={`px-2 py-0.5 rounded-full text-[10px] ${ag.installed ? 'bg-[var(--accent-soft)] text-[var(--accent)]' : 'bg-[var(--surface-elevated)] text-[var(--text-muted)]'}`}>
                            {ag.installed ? t.mcp.agentInstalled : t.mcp.agentNotInstalled}
                          </span>
                        </div>
                        <div className="text-[11px] text-[var(--text-secondary)] mt-0.5">{ag.mechanism}</div>
                        <div className="text-[10px] text-[var(--text-muted)] truncate selectable">{ag.target_path}</div>
                      </div>
                      <button
                        disabled={busy}
                        onClick={() =>
                          runAction('Agent Integration', async () => {
                            const updated = await invoke<AgentIntegrationStatus>('gui_toggle_agent_integration', {
                              agentId: ag.id,
                              enable: !ag.installed,
                            })
                            setAgentIntegrations((prev) => prev.map((x) => (x.id === ag.id ? updated : x)))
                            notify(`${ag.name}: ${updated.installed ? t.mcp.agentInstalled : t.mcp.agentNotInstalled}`, 'ok')
                          })
                        }
                        className={`px-3 py-1.5 rounded-xl text-xs font-semibold cursor-pointer shrink-0 ${
                          ag.installed
                            ? 'bg-[var(--surface-elevated)] text-[var(--text-primary)]'
                            : 'bg-[var(--accent)] text-white'
                        }`}
                      >
                        {ag.installed ? t.mcp.agentUninstallBtn : t.mcp.agentInstallBtn}
                      </button>
                    </div>
                  ))}
                </div>
              </div>

              <div className="p-4 rounded-2xl bg-[var(--surface-card)] border border-[var(--border-subtle)] flex items-center justify-between">
                <div>
                  <div className="text-sm font-semibold">{t.mcp.title}</div>
                  <div className="text-xs text-[var(--text-secondary)] mt-0.5">
                    {t.mcp.desc}
                  </div>
                </div>
                <button
                  onClick={() =>
                    runAction('MCP Scan', async () => {
                      const files = await invoke<DiscoveredMcpFile[]>('gui_discover_mcp')
                      setMcpFiles(files)
                      notify(`${files.length} configs`, 'ok')
                    })
                  }
                  className="px-3 py-2 rounded-xl bg-[var(--surface-elevated)] text-xs font-semibold flex items-center gap-1.5 cursor-pointer"
                >
                  <RefreshCw className="w-3.5 h-3.5" /> {t.mcp.rescan}
                </button>
              </div>

              {mcpFiles.length === 0 ? (
                <div className="p-6 rounded-2xl bg-[var(--surface-card)] border border-[var(--border-subtle)] text-xs text-[var(--text-secondary)] space-y-2">
                  <div>{t.mcp.notFound1}</div>
                  <div>{t.mcp.notFound2}</div>
                </div>
              ) : (
                mcpFiles.map((file) => (
                  <div key={file.config_path} className="p-4 rounded-2xl bg-[var(--surface-card)] border border-[var(--border-subtle)] space-y-3">
                    <div className="flex items-center justify-between">
                      <div className="text-sm font-semibold">{file.client_name}</div>
                      <div className="text-[11px] text-[var(--text-muted)] selectable">{file.config_path}</div>
                    </div>
                    <div className="space-y-2">
                      {file.servers.map((srv) => (
                        <div key={srv.name} className="p-3 rounded-xl bg-[var(--canvas)] border border-[var(--border-subtle)] flex items-center justify-between gap-3">
                          <div className="min-w-0 flex-1">
                            <div className="text-xs font-semibold flex items-center gap-2">
                              <span>{srv.name}</span>
                              {srv.wrapped_by_tokencut && (
                                <span className="px-2 py-0.5 rounded-full text-[10px] bg-[var(--accent-soft)] text-[var(--accent)]">
                                  {t.mcp.wrappedBadge}
                                </span>
                              )}
                            </div>
                            <div className="text-[11px] text-[var(--text-secondary)] truncate mt-0.5 selectable">
                              {srv.command} {srv.args.join(' ')}
                            </div>
                          </div>
                          <button
                            disabled={busy}
                            onClick={() =>
                              runAction('切换 MCP 接管', async () => {
                                const nowWrapped = await invoke<boolean>('gui_toggle_mcp_wrap', {
                                  configPath: file.config_path,
                                  serverName: srv.name,
                                  enable: !srv.wrapped_by_tokencut,
                                })
                                setMcpFiles(await invoke<DiscoveredMcpFile[]>('gui_discover_mcp'))
                                notify(
                                  nowWrapped ? `已为 ${srv.name} 开启 tokencut 瘦身代理` : `已还原 ${srv.name} 原始配置`,
                                  'ok',
                                )
                              })
                            }
                            className={`px-3 py-1.5 rounded-xl text-xs font-semibold cursor-pointer shrink-0 ${
                              srv.wrapped_by_tokencut
                                ? 'bg-[var(--surface-elevated)] text-[var(--text-primary)]'
                                : 'bg-[var(--accent)] text-white'
                            }`}
                          >
                            {srv.wrapped_by_tokencut ? t.mcp.restoreBtn : t.mcp.enableBtn}
                          </button>
                        </div>
                      ))}
                    </div>
                  </div>
                ))
              )}

              <div className="p-4 rounded-2xl bg-[var(--surface-card)] border border-[var(--border-subtle)] space-y-2">
                <div className="flex items-center justify-between">
                  <span className="text-xs font-semibold">{t.mcp.manualTitle}</span>
                  <button
                    onClick={() => void copyText(sampleSnippet, 'JSON copied')}
                    className="px-2.5 py-1 rounded-lg bg-[var(--surface-elevated)] text-xs flex items-center gap-1 cursor-pointer"
                  >
                    <Copy className="w-3 h-3" /> {t.mcp.copyConfig}
                  </button>
                </div>
                <pre className="p-3 rounded-xl bg-[var(--canvas)] border border-[var(--border-subtle)] text-[11px] overflow-x-auto selectable">
                  {sampleSnippet}
                </pre>
              </div>
            </div>
          )}

          {tab === 'archive' && (
            <div className="max-w-5xl mx-auto space-y-4">
              <div className="p-4 rounded-2xl bg-[var(--surface-card)] border border-[var(--border-subtle)] flex gap-2">
                <div className="relative flex-1">
                  <Search className="w-3.5 h-3.5 text-[var(--text-muted)] absolute left-3 top-2.5" />
                  <input
                    value={searchKw}
                    onChange={(e) => setSearchKw(e.target.value)}
                    onKeyDown={(e) => {
                      if (e.key === 'Enter') {
                        void runAction('全文检索', async () => {
                          setHits(await invoke<SearchHit[]>('gui_search_chunks', { query: searchKw, limit: 12 }))
                        })
                      }
                    }}
                    placeholder={t.archive.searchPlaceholder}
                    className="w-full pl-8 pr-3 py-2 rounded-xl bg-[var(--canvas)] border border-[var(--border-strong)] text-xs"
                  />
                </div>
                <button
                  onClick={() =>
                    runAction('Search', async () => {
                      setHits(await invoke<SearchHit[]>('gui_search_chunks', { query: searchKw, limit: 12 }))
                    })
                  }
                  className="px-4 py-2 rounded-xl bg-[var(--accent)] text-white text-xs font-semibold cursor-pointer"
                >
                  {t.archive.searchBtn}
                </button>
              </div>

              {hits.length > 0 && (
                <div className="p-4 rounded-2xl bg-[var(--surface-card)] border border-[var(--border-subtle)] space-y-2">
                  <div className="text-xs font-semibold text-[var(--accent)]">{t.archive.hitsTitle} ({hits.length})</div>
                  {hits.map((h) => (
                    <div
                      key={h.chunk_id}
                      onClick={() =>
                        void runAction('读取原文', async () => {
                          const text = await invoke<string>('gui_read_chunk', { chunkId: h.chunk_id })
                          setChunkPreview({ id: h.chunk_id, text })
                        })
                      }
                      className="p-3 rounded-xl bg-[var(--canvas)] border border-[var(--border-subtle)] text-xs cursor-pointer hover:border-[var(--accent)]"
                    >
                      <div className="font-semibold">
                        chunk #{h.chunk_id} · {h.source}
                      </div>
                      <div className="text-[var(--text-secondary)] mt-1 whitespace-pre-wrap selectable">{h.snippet}</div>
                    </div>
                  ))}
                </div>
              )}

              <div className="p-4 rounded-2xl bg-[var(--surface-card)] border border-[var(--border-subtle)] space-y-2">
                <div className="flex items-center justify-between">
                  <div className="text-xs font-semibold">{t.archive.recentTitle} ({events.length})</div>
                  {events.length > 0 && (
                    <button
                      onClick={() =>
                        runAction('Clear', async () => {
                          await invoke('gui_clear_archive')
                          setEvents([])
                          setHits([])
                          setChunkPreview(null)
                          void loadStatsAndExe()
                        })
                      }
                      className="px-2.5 py-1 rounded-lg bg-red-500/10 text-red-500 text-[11px] font-medium cursor-pointer"
                    >
                      {t.archive.clearAll}
                    </button>
                  )}
                </div>
                {events.length === 0 ? (
                  <div className="text-xs text-[var(--text-secondary)] py-8 text-center">
                    {t.archive.empty}
                  </div>
                ) : (
                  <div className="space-y-1.5">
                    {events.map((ev) => {
                      const pct =
                        ev.original_bytes > 0
                          ? (((ev.original_bytes - ev.compressed_bytes) / ev.original_bytes) * 100).toFixed(1)
                          : '0.0'
                      return (
                        <div
                          key={ev.id}
                          onClick={() =>
                            void runAction('读取原文', async () => {
                              const text = await invoke<string>('gui_read_chunk', { chunkId: ev.id })
                              setChunkPreview({ id: ev.id, text })
                            })
                          }
                          className="p-2.5 rounded-xl bg-[var(--canvas)] border border-[var(--border-subtle)] flex items-center justify-between text-xs cursor-pointer hover:border-[var(--accent)]"
                        >
                          <div className="flex items-center gap-2 min-w-0">
                            <span className="px-2 py-0.5 rounded-md bg-[var(--accent-soft)] text-[var(--accent)] text-[10px]">
                              {ev.kind}
                            </span>
                            <span className="truncate font-medium">{ev.source}</span>
                          </div>
                          <span className="text-[var(--text-secondary)] shrink-0">
                            {fmtBytes(ev.original_bytes)} → {fmtBytes(ev.compressed_bytes)} (省 {pct}% · {ev.saved_tokens} tok)
                          </span>
                        </div>
                      )
                    })}
                  </div>
                )}
              </div>

              {chunkPreview && (
                <div className="p-4 rounded-2xl bg-[var(--surface-card)] border border-[var(--accent)] space-y-2">
                  <div className="flex items-center justify-between text-xs font-semibold">
                    <span>{t.archive.previewTitle} #{chunkPreview.id}</span>
                    <button onClick={() => setChunkPreview(null)} className="text-[var(--text-secondary)] cursor-pointer">
                      {t.archive.close}
                    </button>
                  </div>
                  <pre className="p-3 rounded-xl bg-[var(--canvas)] text-[11px] max-h-72 overflow-y-auto whitespace-pre-wrap selectable">
                    {chunkPreview.text}
                  </pre>
                </div>
              )}
            </div>
          )}

          {tab === 'lab' && (
            <div className="max-w-5xl mx-auto space-y-4">
              <div className="p-4 rounded-2xl bg-[var(--surface-card)] border border-[var(--border-subtle)] space-y-3">
                <div className="flex items-center justify-between">
                  <div className="text-sm font-semibold flex items-center gap-2">
                    <Sparkles className="w-4 h-4 text-[var(--accent)]" /> {t.lab.title}
                  </div>
                  <div className="flex gap-1.5">
                    <button
                      onClick={() => setLabMode('text')}
                      className={`px-3 py-1 rounded-lg text-xs cursor-pointer ${
                        labMode === 'text' ? 'bg-[var(--accent)] text-white font-semibold' : 'bg-[var(--surface-elevated)]'
                      }`}
                    >
                      {t.lab.modeText}
                    </button>
                    <button
                      onClick={() => setLabMode('cmd')}
                      className={`px-3 py-1 rounded-lg text-xs cursor-pointer ${
                        labMode === 'cmd' ? 'bg-[var(--accent)] text-white font-semibold' : 'bg-[var(--surface-elevated)]'
                      }`}
                    >
                      {t.lab.modeCmd}
                    </button>
                  </div>
                </div>

                {labMode === 'text' ? (
                  <>
                    <textarea
                      value={labInput}
                      onChange={(e) => setLabInput(e.target.value)}
                      rows={6}
                      className="w-full p-3 rounded-xl bg-[var(--canvas)] border border-[var(--border-strong)] text-xs font-mono"
                    />
                    <button
                      disabled={busy}
                      onClick={() =>
                        runAction('Compress', async () => {
                          const r = await invoke<LabResult>('gui_compress_text', { text: labInput, source: 'lab_paste' })
                          setLabRes(r)
                          void loadStatsAndExe()
                          notify(`${t.lab.saved} ${(r.saved_ratio * 100).toFixed(1)}% (#${r.chunk_id})`, 'ok')
                        })
                      }
                      className="px-4 py-2 rounded-xl bg-[var(--accent)] text-white text-xs font-semibold cursor-pointer"
                    >
                      {t.lab.btnCompress}
                    </button>
                  </>
                ) : (
                  <div className="flex gap-2">
                    <input
                      value={labCmd}
                      onChange={(e) => setLabCmd(e.target.value)}
                      placeholder={t.lab.cmdPlaceholder}
                      className="flex-1 px-3 py-2 rounded-xl bg-[var(--canvas)] border border-[var(--border-strong)] text-xs font-mono"
                    />
                    <button
                      disabled={busy}
                      onClick={() =>
                        runAction('Exec', async () => {
                          const r = await invoke<LabResult>('gui_exec_command', { cmdLine: labCmd })
                          setLabRes(r)
                          void loadStatsAndExe()
                          notify(`${fmtBytes(r.original_bytes)} → ${fmtBytes(r.compressed_bytes)}`, 'ok')
                        })
                      }
                      className="px-4 py-2 rounded-xl bg-[var(--accent)] text-white text-xs font-semibold cursor-pointer"
                    >
                      {t.lab.btnExec}
                    </button>
                  </div>
                )}
              </div>

              {labRes && (
                <div className="p-4 rounded-2xl bg-[var(--surface-card)] border border-[var(--border-subtle)] space-y-2">
                  <div className="flex items-center justify-between text-xs">
                    <span className="font-semibold">
                      {t.lab.detectedKind}: {labRes.kind} · {t.lab.original} {fmtBytes(labRes.original_bytes)} → {t.lab.slimmed}{' '}
                      <strong className="text-[var(--accent)]">{fmtBytes(labRes.compressed_bytes)}</strong> ({t.lab.saved}{' '}
                      <strong className="text-[var(--accent)]">{(labRes.saved_ratio * 100).toFixed(1)}%</strong>)
                    </span>
                    <button
                      onClick={() => void copyText(labRes.output, 'Copied')}
                      className="px-2.5 py-1 rounded-lg bg-[var(--surface-elevated)] flex items-center gap-1 cursor-pointer"
                    >
                      <Copy className="w-3 h-3" /> {t.lab.copyResult}
                    </button>
                  </div>
                  <pre className="p-3 rounded-xl bg-[var(--canvas)] border border-[var(--border-subtle)] text-xs max-h-80 overflow-y-auto whitespace-pre-wrap selectable">
                    {labRes.output}
                  </pre>
                </div>
              )}
            </div>
          )}
        </main>
      </div>
    </div>
  )
}
