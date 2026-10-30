# Issue tracker: GitHub

任务与规格保存在 https://github.com/nineofoursyrup/durio-desktop/issues。
使用 gh CLI，并显式指定 --repo nineofoursyrup/durio-desktop。

## 常用操作

- 创建：gh issue create --repo nineofoursyrup/durio-desktop --title "..." --body-file <file>
- 读取：gh issue view <number> --repo nineofoursyrup/durio-desktop --json number,title,body,labels,comments
- 列表：gh issue list --repo nineofoursyrup/durio-desktop --state open --json number,title,body,labels
- 评论：gh issue comment <number> --repo nineofoursyrup/durio-desktop --body-file <file>
- 标签：gh issue edit <number> --repo nineofoursyrup/durio-desktop --add-label "..." 或 --remove-label "..."
- 关闭：gh issue close <number> --repo nineofoursyrup/durio-desktop

多行正文写入临时文件，通过 --body-file 传入。
技能要求“发布到任务系统”时，指创建 GitHub Issue；
要求“获取相关任务”时，读取 Issue 正文、标签与评论。
写入操作遵循当前任务的用户授权。

## 父子任务与依赖

优先使用 GitHub 原生子任务和依赖关系。
不可用时，在子任务正文标注 Part of #<parent> 和 Blocked by: #<number>，
并在父任务中维护子任务清单。全部阻塞任务关闭后才视为解除阻塞。

## Pull requests as a triage surface

**PRs as a request surface: no.**
