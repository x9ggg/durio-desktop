import type { GitCapture, RestoreChanges, RestoreGitCheck } from '@durio/protocol';
import { detachedHeadText } from './gitTreeView.ts';

function position(capture: GitCapture | null): string {
  if (!capture) return '不是 Git 仓库';
  // 游离 HEAD 总有提交（GitCapture 的约定）；分支为空即游离。
  if (capture.branch === null) return detachedHeadText(capture.head ?? '');
  const head = capture.head ? `@${capture.head.slice(0, 8)}` : '尚无提交';
  return `${capture.branch} ${head}`;
}

/** 恢复前的 Git 位置说明；文件版本规则仍由宿主判定。 */
export function restoreGitNotice(check: RestoreGitCheck): string | undefined {
  if (check.state === 'unavailable') {
    return `无法比较捕获时与当前的 HEAD：${check.detail}。可以继续按文件版本预检恢复。`;
  }
  if (check.state === 'changed') {
    const difference = check.headChanged ? 'HEAD 与捕获时不同。' : '分支与捕获时不同（HEAD 相同）。';
    return `捕获时：${position(check.captured)}；当前：${position(check.current)}。${difference}恢复仅还原所选工作文件，保留当前 index；文件版本冲突仍默认整批暂缓。`;
  }
  return undefined;
}

type RestoreHost = {
  precheck: (batchId: string) => Promise<RestoreGitCheck>;
  restore: (request: RestoreChanges) => void;
};

/** 先展示预检；新的请求、取消和切换 Workspace 都令旧结果失效。 */
export function restorePrecheckFlow(host: RestoreHost, show: (text: string | undefined) => void) {
  let revision = Symbol();
  let pending: RestoreChanges | undefined;
  function cancel() {
    revision = Symbol();
    pending = undefined;
    show(undefined);
  }
  function proceed() {
    const request = pending;
    cancel();
    if (request) host.restore(request);
  }
  async function request(request: RestoreChanges) {
    cancel();
    const mine = revision;
    let check: RestoreGitCheck;
    try {
      check = await host.precheck(request.batchId);
    } catch (error) {
      if (mine === revision) throw error;
      return;
    }
    if (mine !== revision) return;
    pending = request;
    const text = restoreGitNotice(check);
    if (text) show(text);
    else proceed();
  }
  return { request, cancel, continue: proceed };
}
