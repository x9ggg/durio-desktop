import type { GitEffect, GitHead, GitOperation, ToolGitEffects } from '@durio/protocol';

const OPERATION: Record<GitOperation, string> = {
  merge: 'merge',
  rebase: 'rebase',
  cherryPick: 'cherry-pick',
  revert: 'revert',
};

/** 时段观察与造成者分开呈现，不把没有采集的记录解释成无变化。 */
export function gitEffectFacts(observation?: ToolGitEffects): [string, string][] {
  if (!observation) return [];
  const facts: [string, string][] = [
    ['Git 效果', summary(observation)],
    ['Git 观察范围', '不跟踪 index、stash、远端引用与仓库配置'],
  ];
  if (observation.state === 'changed' && observation.attributionUncertain) facts.push(['Git 效果归属', '归属不确定']);
  return facts;
}

function summary(observation: ToolGitEffects): string {
  switch (observation.state) {
    case 'unchanged':
      return '该 ToolCall 期间未观察到 Git 变化';
    case 'notCollected':
      return `Git 效果未采集：${observation.detail}`;
    case 'changed':
      return `发生在该 ToolCall 期间：${observation.effects.map(effectText).join('；')}`;
  }
}

function headName(head: GitHead): string {
  return head.kind === 'branch' ? head.name : `游离 HEAD @ ${head.sha}`;
}

function effectText(effect: GitEffect): string {
  switch (effect.kind) {
    case 'newCommit':
      return `新提交 ${effect.sha}`;
    case 'branchSwitched':
      return `HEAD／分支变化 ${headName(effect.from)} → ${headName(effect.to)}`;
    case 'branchCreated':
      return `新建分支 ${effect.name} @ ${effect.sha}`;
    case 'branchDeleted':
      return `删除分支 ${effect.name} @ ${effect.sha}`;
    case 'historyRewritten':
      return `改写历史 ${effect.branch}：${effect.before} → ${effect.after}`;
    case 'branchAdvanced':
      return `分支前移 ${effect.branch}：${effect.before} → ${effect.after}`;
    case 'operationStarted':
      return `开始 ${OPERATION[effect.operation]}`;
    case 'operationEnded':
      return `结束 ${OPERATION[effect.operation]}`;
  }
}
