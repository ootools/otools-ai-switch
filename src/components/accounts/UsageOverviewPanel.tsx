import { keepPreviousData, useQuery, useQueryClient } from "@tanstack/react-query";
import { BarChart3, List, ScrollText, Settings2 } from "lucide-react";
import { useState } from "react";
import { ModelPricingDialog } from "./ModelPricingDialog";
import { MotionNumber } from "../motion/MotionPrimitives";
import { UsageTrendChart } from "./UsageTrendChart";
import { exportUsageCsv, getQuotaOverview, getUsageOverview, refreshRouteCredentialsQuota } from "../../lib/api/client";
import { formatCompactCount, formatCostMicros, formatExactCount } from "../../lib/usageFormat";
import {
  errorMessage,
  formatTime,
  formatTps,
  periodSince,
  periods,
  usagePageSize as pageSize,
  usageRefreshMs as refreshMs,
  type Period,
} from "../../lib/usageView";
import type {
  UsageOverview,
  QuotaOverview,
  UsageOverviewGroupRow,
} from "../../lib/api/types";

const groupDimensions = [
  { key: "model", label: "模型", header: "模型", field: "by_model" },
  { key: "platform", label: "平台", header: "平台", field: "by_platform" },
  { key: "account", label: "账号", header: "账号", field: "by_account" },
  { key: "source", label: "来源", header: "来源", field: "by_source" },
] as const;

type GroupDimension = (typeof groupDimensions)[number]["key"];

/** The grouped numbers as a table, or the same numbers over time as bars. */
const groupViews = [
  { key: "list", label: "列表", Icon: List },
  { key: "chart", label: "图表", Icon: BarChart3 },
] as const;

type GroupView = (typeof groupViews)[number]["key"];

/** The Stats page stays one sidebar item; speed is an in-page view. */
type OverviewView = "usage" | "speed" | "quota";

/** Rows shown in a grouping table before the rest are summarized away. */
const groupRowLimit = 12;

function SummaryCard({
  label,
  value,
  title,
}: {
  label: string;
  value: string;
  title: string;
}) {
  return (
    <div className="rounded-xl border border-stone-200 bg-stone-50 p-3">
      <p className="text-[11px] font-medium text-stone-500">{label}</p>
      <p className="mt-1 text-lg font-semibold text-stone-950" title={title}>
        <MotionNumber value={value} />
      </p>
    </div>
  );
}

function GroupTable({
  header,
  rows,
}: {
  header: string;
  rows: UsageOverviewGroupRow[];
}) {
  const shown = rows.slice(0, groupRowLimit);
  const hidden = rows.length - shown.length;
  return (
    <div className="overflow-hidden rounded-xl border border-stone-200">
      <div className="grid grid-cols-[1.6fr_0.6fr_0.8fr_0.8fr_0.8fr_0.8fr] gap-2 border-b border-stone-100 bg-stone-50 px-3 py-2 text-[11px] font-medium text-stone-500">
        <span>{header}</span>
        <span className="text-right">请求</span>
        <span className="text-right">输入</span>
        <span className="text-right">输出</span>
        <span className="text-right">缓存</span>
        <span className="text-right">费用</span>
      </div>
      {shown.length === 0 ? (
        <p className="px-3 py-3 text-[12px] text-stone-500">当前筛选范围内没有数据。</p>
      ) : (
        <div className="divide-y divide-stone-100">
          {shown.map((row) => (
            <div
              className="grid grid-cols-[1.6fr_0.6fr_0.8fr_0.8fr_0.8fr_0.8fr] gap-2 px-3 py-2 text-[12px]"
              key={row.key}
            >
              <span className="truncate text-stone-800" title={row.key}>
                {row.key}
              </span>
              <span className="text-right text-stone-600" title={formatExactCount(row.request_count)}>
                {formatCompactCount(row.request_count)}
              </span>
              <span className="text-right text-stone-600" title={formatExactCount(row.input_tokens)}>
                {formatCompactCount(row.input_tokens)}
              </span>
              <span className="text-right text-stone-600" title={formatExactCount(row.output_tokens)}>
                {formatCompactCount(row.output_tokens)}
              </span>
              <span
                className="text-right text-stone-600"
                title={`缓存读取 ${formatExactCount(row.cache_read_tokens)}；缓存写入 ${formatExactCount(row.cache_write_tokens)}`}
              >
                {formatCompactCount(row.cache_read_tokens + row.cache_write_tokens)}
              </span>
              <span className="text-right text-stone-800">{formatCostMicros(row.cost_micros)}</span>
            </div>
          ))}
        </div>
      )}
      {hidden > 0 ? (
        <p className="border-t border-stone-100 px-3 py-2 text-[11px] text-stone-500">
          另有 {hidden} 项未显示。
        </p>
      ) : null}
    </div>
  );
}

/** Quota tab: read-only snapshot plus renewal warnings from the backend. */
function QuotaView({ data }: { data: QuotaOverview }) {
  const queryClient = useQueryClient();
  const [refreshing, setRefreshing] = useState(false);
  const [message, setMessage] = useState<string | null>(null);

  const refresh = async () => {
    setRefreshing(true);
    setMessage(null);
    try {
      const outcomes = await refreshRouteCredentialsQuota("codex");
      await queryClient.invalidateQueries({ queryKey: ["quota-overview"] });
      const failed = outcomes.filter((outcome) => !outcome.updated).length;
      setMessage(
        failed > 0
          ? `已刷新 ${outcomes.length - failed} 个账号，${failed} 个失败。`
          : `已刷新 ${outcomes.length} 个账号。`,
      );
    } catch (error) {
      setMessage(errorMessage(error));
    } finally {
      setRefreshing(false);
    }
  };

  return (
    <div className="space-y-3">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <p className="text-[12px] text-stone-500">
          官方账号额度快照与续期提醒。刷新会向订阅上游查询，不会改写客户端配置。
        </p>
        <button
          className="rounded-lg border border-stone-200 bg-white px-2.5 py-1.5 text-[11px] font-semibold text-stone-600 motion-control hover:bg-stone-50 disabled:opacity-40"
          disabled={refreshing}
          onClick={() => void refresh()}
          type="button"
        >
          {refreshing ? "刷新中…" : "刷新额度"}
        </button>
      </div>
      {message ? <p className="text-[11px] text-stone-500">{message}</p> : null}
      <div className="grid gap-2 sm:grid-cols-3">
        <SummaryCard
          label="官方账号"
          title={formatExactCount(data.official_account_count)}
          value={formatCompactCount(data.official_account_count)}
        />
        <SummaryCard
          label="有额度数据"
          title={formatExactCount(data.with_quota_count)}
          value={formatCompactCount(data.with_quota_count)}
        />
        <SummaryCard
          label="续期提醒"
          title={formatExactCount(data.reminders.length)}
          value={formatCompactCount(data.reminders.length)}
        />
      </div>
      {data.reminders.length > 0 ? (
        <div className="space-y-1 rounded-xl border border-amber-200 bg-amber-50 px-3 py-2 text-[12px] text-amber-900">
          {data.reminders.map((reminder) => (
            <p key={`${reminder.credential_id}-${reminder.window}`}>
              <span className="font-semibold">{reminder.display_name}</span> · {reminder.message}
            </p>
          ))}
        </div>
      ) : null}
      <div className="overflow-hidden rounded-xl border border-stone-200 bg-white">
        <div className="grid grid-cols-[1.4fr_0.8fr_0.8fr_0.8fr_1.2fr] gap-2 border-b border-stone-100 bg-stone-50 px-3 py-2 text-[11px] font-medium text-stone-500">
          <span>账号</span>
          <span className="text-right">5h 剩余</span>
          <span className="text-right">周剩余</span>
          <span className="text-right">限额</span>
          <span className="text-right">最近重置</span>
        </div>
        {data.rows.length === 0 ? (
          <p className="px-3 py-4 text-[12px] text-stone-500">还没有官方订阅账号。</p>
        ) : (
          <div className="divide-y divide-stone-100">
            {data.rows.map((row) => (
              <div
                className="grid grid-cols-[1.4fr_0.8fr_0.8fr_0.8fr_1.2fr] gap-2 px-3 py-2 text-[12px]"
                key={row.id}
              >
                <span className="truncate text-stone-800" title={row.display_name}>
                  {row.display_name}
                  <span className="ml-1 text-[10px] text-stone-400">{row.provider}</span>
                </span>
                <span className="text-right text-stone-600">{formatCompactCount(row.primary_remain ?? 0)}</span>
                <span className="text-right text-stone-600">{formatCompactCount(row.weekly_remain ?? 0)}</span>
                <span className="text-right text-stone-600">
                  {row.quota_limit == null ? "—" : formatCompactCount(row.quota_limit)}
                </span>
                <span className="truncate text-right text-stone-500" title={row.reset_primary ?? undefined}>
                  {formatTime(row.reset_primary)}
                </span>
              </div>
            ))}
          </div>
        )}
      </div>
    </div>
  );
}

/**
 * Speed view. Only proxy-backed rows have HTTP timing: a CLI transcript has no
 * network start/first-token instants, so it is excluded rather than counted as
 * a zero. The sample counts beside each number are the honest denominator.
 */
function SpeedView({ overview, onOpenLog }: { overview: UsageOverview; onOpenLog?: () => void }) {
  const speed = overview.speed;
  return (
    <div className="space-y-3">
      <div className="grid gap-2 sm:grid-cols-2 lg:grid-cols-4">
        <SummaryCard
          label="TTFT 中位数"
          title={`样本 ${formatExactCount(speed.ttft_sample_count)} 条`}
          value={speed.ttft_p50_ms == null ? "—" : `${speed.ttft_p50_ms} ms`}
        />
        <SummaryCard
          label="TTFT p95"
          title={`样本 ${formatExactCount(speed.ttft_sample_count)} 条`}
          value={speed.ttft_p95_ms == null ? "—" : `${speed.ttft_p95_ms} ms`}
        />
        <SummaryCard
          label="输出 TPS 中位数"
          title={`样本 ${formatExactCount(speed.tps_sample_count)} 条；TPS = 输出 token ÷ (总耗时 − TTFT)`}
          value={formatTps(speed.tps_p50_milli)}
        />
        <SummaryCard
          label="输出 TPS p95"
          title={`样本 ${formatExactCount(speed.tps_sample_count)} 条`}
          value={formatTps(speed.tps_p95_milli)}
        />
      </div>
      <p className="text-[11px] text-stone-400">
        仅统计经过本代理且成功的请求。本机 CLI 会话记录没有网络时间戳，不参与速度统计；流式请求才可能产生首 token 样本，
        非流式与失败请求同样不计入。单条请求的首字时间与输出速度请到「请求日志」查看。
      </p>
      {onOpenLog ? (
        <button
          onClick={onOpenLog}
          type="button"
          className="inline-flex items-center gap-1.5 rounded-lg border border-stone-200 bg-white px-3 py-1.5 text-[12px] font-semibold text-stone-700 motion-control hover:bg-stone-50"
        >
          <ScrollText aria-hidden="true" className="h-3.5 w-3.5" />
          查看请求日志
        </button>
      ) : null}
    </div>
  );
}

/**
 * `standalone` renders the panel as a top-level page instead of a section
 * hanging under the account workspace's filter bar.
 */
export function UsageOverviewPanel({
  standalone = false,
  onOpenLog,
}: {
  standalone?: boolean;
  onOpenLog?: () => void;
} = {}) {
  const [period, setPeriod] = useState<Period>("today");
  const [dimension, setDimension] = useState<GroupDimension | null>(null);
  const [groupView, setGroupView] = useState<GroupView>("list");
  const [pricingOpen, setPricingOpen] = useState(false);
  const [view, setView] = useState<OverviewView>("usage");
  const [customSince, setCustomSince] = useState("");
  const [customUntil, setCustomUntil] = useState("");
  const [exporting, setExporting] = useState(false);
  const [exportNote, setExportNote] = useState<string | null>(null);

  // Custom bounds are explicit and stable, so they belong in the key. Rolling
  // presets derive `since` from `now` and deliberately stay out of it — putting
  // a derived timestamp in the key would refetch on every render.
  const customBounds = period === "custom" ? `${customSince}|${customUntil}` : null;
  const customValid =
    period !== "custom" ||
    (Boolean(customSince) &&
      Boolean(customUntil) &&
      new Date(customSince).getTime() < new Date(customUntil).getTime());
  const query = useQuery({
    // The Stats page reads aggregate totals and groups, never the per-page
    // rows. Pinning page 1 keeps its cache key stable while the log page owns
    // its own paging state.
    queryKey: ["usage-overview", period, 1, pageSize, customBounds],
    queryFn: () =>
      getUsageOverview(
        periodSince(period, customSince),
        1,
        pageSize,
        period === "custom" && customUntil ? new Date(customUntil).toISOString() : null,
      ),
    enabled: customValid,
    placeholderData: keepPreviousData,
    refetchInterval: refreshMs,
  });

  const quotaQuery = useQuery({
    queryKey: ["quota-overview"],
    queryFn: getQuotaOverview,
    refetchInterval: refreshMs,
    enabled: view === "quota",
  });

  const overview = query.data;
  const totals = overview?.totals;
  const cacheTotal = (totals?.cache_write_tokens ?? 0) + (totals?.cache_read_tokens ?? 0);
  const tokenTotal = (totals?.input_tokens ?? 0) + (totals?.output_tokens ?? 0) + cacheTotal;
  // Every prompt token is exactly one of three things — read from the cache, written
  // into it, or sent fresh — so their sum is the denominator, with no double counting.
  // Cache writes stay in it even though they are misses: a window spent building
  // caches genuinely is a poor hit rate. Output tokens are not part of a prompt and
  // are left out entirely, which would otherwise dilute the ratio with generation.
  const promptTokens =
    (totals?.input_tokens ?? 0) +
    (totals?.cache_write_tokens ?? 0) +
    (totals?.cache_read_tokens ?? 0);
  const cacheHitRate = promptTokens > 0 ? (totals?.cache_read_tokens ?? 0) / promptTokens : null;

  const selectPeriod = (next: Period) => {
    setPeriod(next);
    setExportNote(null);
  };

  const handleExport = async () => {
    if (!customValid || exporting) {
      return;
    }
    setExporting(true);
    setExportNote(null);
    try {
      const result = await exportUsageCsv(
        periodSince(period, customSince),
        period === "custom" && customUntil ? new Date(customUntil).toISOString() : null,
      );
      const url = URL.createObjectURL(new Blob([result.content], { type: "text/csv;charset=utf-8" }));
      const link = document.createElement("a");
      link.href = url;
      link.download = `ai-switch-usage-${period}.csv`;
      link.click();
      URL.revokeObjectURL(url);
      setExportNote(
        result.truncated
          ? `已导出前 50000 条（共 ${formatExactCount(result.row_count)} 条，已达上限）。`
          : `已导出 ${formatExactCount(result.row_count)} 条请求。`,
      );
    } catch (error) {
      setExportNote(errorMessage(error));
    } finally {
      setExporting(false);
    }
  };

  const activeGroup = groupDimensions.find((item) => item.key === dimension);
  const groupRows = !overview || !activeGroup ? [] : overview.groups[activeGroup.field];
  const activeSeries = !overview || !activeGroup ? [] : overview.series[activeGroup.field];
  // First-screen trend: one "全部" series summing every dimension row.
  const totalSeries = overview
    ? [{
        key: "全部",
        tokens: overview.series.buckets.map((_, index) =>
          overview.series.by_model.reduce((sum, row) => sum + (row.tokens[index] ?? 0), 0),
        ),
      }]
    : [];
  const chartRows = totalSeries;
  const chartLabel = "全部";

  const integrityNotes = (() => {
    if (!overview) {
      return [];
    }
    const { integrity } = overview;
    const notes = [`已扫描 ${formatExactCount(integrity.scanned_file_count)} 个会话文件`];
    if (integrity.truncated) {
      notes.push("会话文件数量超过扫描上限，以下数字不完整");
    }
    if (integrity.unpriced_request_count > 0) {
      notes.push(
        `其中 ${formatExactCount(integrity.unpriced_request_count)} 个请求的模型没有价格数据，未计入费用`,
      );
    }
    if (integrity.estimated_price_request_count > 0) {
      notes.push(
        `${formatExactCount(integrity.estimated_price_request_count)} 个请求的费用按本地价格表估算`,
      );
    }
    if (integrity.unmatchable_proxy_row_count > 0) {
      notes.push(
        `${formatExactCount(integrity.unmatchable_proxy_row_count)} 条代理记录无法与会话记录匹配，对应请求可能被重复计入`,
      );
    }
    return notes;
  })();

  return (
    <div
      className={`space-y-3 px-3 py-3 ${standalone ? "" : "border-t border-stone-200/80"}`}
    >
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div>
          <p className="text-[15px] font-semibold tracking-tight text-stone-950">用量总览</p>
          <p className="mt-0.5 text-[12px] text-stone-500">
            合并本机 CLI 会话记录与代理请求，同一请求只计一次
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <div className="flex gap-1 rounded-xl bg-stone-100 p-1">
            {([["usage", "用量"], ["speed", "速度"], ["quota", "额度"]] as const).map(([key, label]) => (
              <button
                aria-pressed={view === key}
                className={`rounded-lg px-2.5 py-1 text-[11px] font-semibold motion-control ${
                  view === key ? "bg-white text-stone-950 shadow-sm" : "text-stone-500 hover:text-stone-900"
                }`}
                key={key}
                onClick={() => setView(key)}
                type="button"
              >
                {label}
              </button>
            ))}
          </div>
          <button
            aria-label="导出 CSV"
            className="rounded-lg border border-stone-200 bg-white px-2.5 py-1.5 text-[11px] font-semibold text-stone-600 motion-control hover:bg-stone-50 disabled:opacity-40"
            disabled={!customValid || exporting}
            onClick={() => void handleExport()}
            title="导出当前时间窗内的全部请求"
            type="button"
          >
            {exporting ? "导出中…" : "导出 CSV"}
          </button>
          <button
            aria-label="配置模型价格"
            className="grid h-8 w-8 place-items-center rounded-lg border border-stone-200 bg-white text-stone-500 motion-control hover:bg-stone-50 hover:text-stone-900"
            onClick={() => setPricingOpen(true)}
            title="配置模型价格"
            type="button"
          >
            <Settings2 aria-hidden="true" className="h-4 w-4" />
          </button>
        </div>
      </div>

      <div className="flex flex-wrap items-center gap-2 rounded-xl border border-stone-200 bg-white px-3 py-2">
        <span className="shrink-0 text-[11px] font-semibold text-stone-500">时间范围</span>
        <div className="flex min-w-0 flex-1 gap-1 overflow-x-auto">
          {periods.map((item) => (
            <button
              className={`shrink-0 rounded-lg px-2 py-1 text-[11px] font-semibold motion-control ${
                period === item.key
                  ? "bg-stone-900 text-white shadow-sm"
                  : "text-stone-500 hover:bg-stone-100 hover:text-stone-900"
              }`}
              key={item.key}
              onClick={() => selectPeriod(item.key)}
              type="button"
            >
              {item.label}
            </button>
          ))}
        </div>
      </div>

      {period === "custom" ? (
        <div className="flex flex-wrap items-center gap-2 rounded-xl border border-stone-200 bg-white px-3 py-2 text-[12px] text-stone-600">
          <label className="flex items-center gap-2">
            从
            <input
              aria-label="自定义开始时间"
              className="rounded-lg border border-stone-200 bg-white px-2 py-1 text-[12px] outline-none focus:border-blue-400"
              onChange={(event) => setCustomSince(event.target.value)}
              type="datetime-local"
              value={customSince}
            />
          </label>
          <label className="flex items-center gap-2">
            到
            <input
              aria-label="自定义结束时间"
              className="rounded-lg border border-stone-200 bg-white px-2 py-1 text-[12px] outline-none focus:border-blue-400"
              onChange={(event) => setCustomUntil(event.target.value)}
              type="datetime-local"
              value={customUntil}
            />
          </label>
          {!customValid ? <span className="text-[11px] text-red-600">开始时间必须早于结束时间</span> : null}
        </div>
      ) : null}
      {exportNote ? <p className="text-[11px] text-stone-500">{exportNote}</p> : null}

      {view === "quota" ? (
        quotaQuery.isError ? (
          <p className="rounded-lg bg-red-50 px-3 py-2 text-[12px] text-red-700" role="alert">
            {errorMessage(quotaQuery.error)}
          </p>
        ) : !quotaQuery.data ? (
          <p className="text-[12px] text-stone-500" role="status">
            正在读取账号额度…
          </p>
        ) : (
          <QuotaView data={quotaQuery.data} />
        )
      ) : query.isError ? (
        <p className="rounded-lg bg-red-50 px-3 py-2 text-[12px] text-red-700" role="alert">
          {errorMessage(query.error)}
        </p>
      ) : !customValid ? (
        <p className="text-[12px] text-stone-500" role="status">
          请选择有效的开始与结束时间。
        </p>
      ) : !overview ? (
        <p className="text-[12px] text-stone-500" role="status">
          正在读取本机会话记录…首次扫描较慢，之后会走缓存。
        </p>
      ) : view === "speed" ? (
        <SpeedView onOpenLog={onOpenLog} overview={overview} />
      ) : (
        <>
          <div className="grid gap-2 sm:grid-cols-2 xl:grid-cols-4">
            <SummaryCard
              label="请求"
              title={formatExactCount(totals?.request_count ?? 0)}
              value={formatCompactCount(totals?.request_count ?? 0)}
            />
            <SummaryCard
              label="Token 总计"
              title={`${formatExactCount(tokenTotal)}（输入 + 输出 + 缓存写入 + 缓存读取）`}
              value={formatCompactCount(tokenTotal)}
            />
            <SummaryCard
              label="输入 Token"
              title={formatExactCount(totals?.input_tokens ?? 0)}
              value={formatCompactCount(totals?.input_tokens ?? 0)}
            />
            <SummaryCard
              label="费用（USD）"
              title={`${((totals?.cost_micros ?? 0) / 1_000_000).toFixed(6)} USD`}
              value={formatCostMicros(totals?.cost_micros ?? 0)}
            />
            <SummaryCard
              label="缓存命中率"
              title={
                cacheHitRate === null
                  ? "窗口内没有提示 Token，无从计算命中率"
                  : `缓存读取 ${formatExactCount(totals?.cache_read_tokens ?? 0)} ÷ 提示 ${formatExactCount(promptTokens)}（输入 + 缓存写入 + 缓存读取，不含输出）`
              }
              value={cacheHitRate === null ? "—" : `${(cacheHitRate * 100).toFixed(1)}%`}
            />
          </div>


          <div className="rounded-2xl border border-stone-200 bg-white p-3 shadow-sm">
            <div className="mb-3 flex flex-wrap items-center justify-between gap-2">
              <div>
                <h2 className="text-[14px] font-semibold text-stone-950">Token 趋势</h2>
                <p className="mt-0.5 text-[11px] text-stone-500">
                  当前时间窗的 Token 总量走势
                </p>
              </div>
            </div>
            {overview && !(activeGroup && groupView === "chart") ? (
              <UsageTrendChart
                buckets={overview.series.buckets}
                dimensionLabel={chartLabel}
                rows={chartRows}
                stale={query.isFetching}
                title="Token 趋势总览"
                undatedRequestCount={overview.series.undated_request_count}
                unit={overview.series.unit}
              />
            ) : null}
          </div>

          {integrityNotes.length > 0 ? (
            <p className="text-[11px] text-stone-400">{integrityNotes.join("；")}。</p>
          ) : null}

          <div className="space-y-2">
            <div className="flex flex-wrap items-center gap-2">
              <span className="text-[12px] font-semibold text-stone-600">分组统计</span>
              <div className="flex flex-wrap gap-1 rounded-xl bg-stone-100 p-1">
                {groupDimensions.map((item) => (
                  <button
                    aria-pressed={dimension === item.key}
                    className={`rounded-lg px-2.5 py-1 text-[11px] font-semibold motion-control ${
                      dimension === item.key
                        ? "bg-white text-stone-950 shadow-sm"
                        : "text-stone-500 hover:text-stone-900"
                    }`}
                    key={item.key}
                    onClick={() => setDimension(dimension === item.key ? null : item.key)}
                    type="button"
                  >
                    {item.label}
                  </button>
                ))}
              </div>
              {activeGroup ? (
                <div className="ml-auto flex gap-1 rounded-lg bg-stone-100 p-0.5">
                  {groupViews.map(({ key, label, Icon }) => (
                    <button
                      aria-label={label}
                      aria-pressed={groupView === key}
                      className={`grid h-7 w-7 place-items-center rounded-md motion-control ${
                        groupView === key
                          ? "bg-white text-stone-950 shadow-sm"
                          : "text-stone-500 hover:text-stone-900"
                      }`}
                      key={key}
                      onClick={() => setGroupView(key)}
                      title={label}
                      type="button"
                    >
                      <Icon aria-hidden="true" className="h-3.5 w-3.5" />
                    </button>
                  ))}
                </div>
              ) : null}
            </div>
            {activeGroup && groupView === "list" ? (
              <GroupTable header={activeGroup.header} rows={groupRows} />
            ) : null}
            {activeGroup && groupView === "chart" && overview ? (
              <UsageTrendChart
                buckets={overview.series.buckets}
                dimensionLabel={activeGroup.label}
                rows={activeSeries}
                stale={query.isFetching}
                undatedRequestCount={overview.series.undated_request_count}
                unit={overview.series.unit}
              />
            ) : null}
          </div>

          {onOpenLog ? (
            <button
              className="flex w-full items-center justify-between gap-3 rounded-xl border border-stone-200 bg-white px-3 py-3 text-left motion-control hover:border-stone-300 hover:bg-stone-50"
              onClick={onOpenLog}
              type="button"
            >
              <span className="flex min-w-0 items-center gap-2">
                <ScrollText aria-hidden="true" className="h-4 w-4 shrink-0 text-stone-400" />
                <span className="min-w-0">
                  <span className="block text-[12px] font-semibold text-stone-800">请求日志</span>
                  <span className="block truncate text-[11px] text-stone-500">
                    查看每条请求的首字时间、输出速度与响应状态
                  </span>
                </span>
              </span>
              <span className="shrink-0 text-[11px] font-semibold text-stone-500">
                {formatExactCount(overview.row_count)} 条 · 前往 →
              </span>
            </button>
          ) : null}
        </>
      )}
      {pricingOpen ? <ModelPricingDialog open onClose={() => setPricingOpen(false)} /> : null}
    </div>
  );
}
