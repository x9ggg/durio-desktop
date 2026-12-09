export { RulesList, TraceDetailPane, type TraceDetailPaneProps } from './TraceDetailPane.tsx';
export { RunPickBar, TraceView, type TraceViewProps } from './TraceView.tsx';
export {
  describeTraceCleanupScope,
  formatDurationMs,
  formatRunClock,
  isAttemptFailed,
  projectAttemptFacts,
  projectAttemptWaterfall,
  projectRunDetailMeta,
  projectTraceOverview,
  projectTraceTableRows,
  reconcileTraceDetail,
  shouldSwitchToContextForToolFocus,
  type AttemptWaterfallRow,
  type AttemptWaterfallView,
  type RunDetailMeta,
  type TraceDetailTab,
  type TraceOverviewStats,
  type TraceTableRow,
} from './traceViewModel.ts';
