// 轻量 Context：由 RightPanel 从 activeDetail.changeBatches 透传批次固定态给 reviewSlot 中的 ReviewPanel，
// 零侵入 App.tsx 与协议层。
import { createContext } from 'react';

export const BatchPinContext = createContext<Readonly<Record<string, boolean>>>({});
