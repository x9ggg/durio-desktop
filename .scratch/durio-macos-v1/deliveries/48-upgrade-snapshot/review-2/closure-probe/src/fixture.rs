// 由 closure-probe 生成：原样摘自 apps/desktop/src-tauri/src/store.rs 与 store/startup/tests.rs
const MIGRATIONS: &[&str] = &["
    CREATE TABLE project (
        id TEXT PRIMARY KEY,
        created_at INTEGER NOT NULL
    ) STRICT;
    CREATE TABLE workspace (
        id TEXT PRIMARY KEY,
        project_id TEXT NOT NULL REFERENCES project(id),
        root_path TEXT NOT NULL UNIQUE,
        registered_at INTEGER NOT NULL
    ) STRICT;
", "
    -- 票 44：一次已接受输入的领域链（票 03）与经中继的模型调用记录（票 11）。
    CREATE TABLE session (
        id TEXT PRIMARY KEY,
        project_id TEXT NOT NULL REFERENCES project(id),
        created_at INTEGER NOT NULL
    ) STRICT;
    CREATE TABLE task (
        id TEXT PRIMARY KEY,
        project_id TEXT NOT NULL REFERENCES project(id),
        workspace_id TEXT NOT NULL REFERENCES workspace(id),
        session_id TEXT NOT NULL REFERENCES session(id),
        created_at INTEGER NOT NULL
    ) STRICT;
    CREATE TABLE turn (
        id TEXT PRIMARY KEY,
        session_id TEXT NOT NULL REFERENCES session(id),
        input TEXT NOT NULL,
        accepted_at INTEGER NOT NULL
    ) STRICT;
    CREATE TABLE agent_instance (
        id TEXT PRIMARY KEY,
        task_id TEXT NOT NULL REFERENCES task(id),
        agent_provider TEXT NOT NULL,
        created_at INTEGER NOT NULL
    ) STRICT;
    CREATE TABLE run (
        id TEXT PRIMARY KEY,
        task_id TEXT NOT NULL REFERENCES task(id),
        turn_id TEXT NOT NULL REFERENCES turn(id),
        agent_instance_id TEXT NOT NULL REFERENCES agent_instance(id),
        project_id TEXT NOT NULL REFERENCES project(id),
        workspace_id TEXT NOT NULL REFERENCES workspace(id),
        workspace_root TEXT NOT NULL,
        agent_provider TEXT NOT NULL,
        sdk_package TEXT NOT NULL,
        sdk_version TEXT NOT NULL,
        adapter_version TEXT NOT NULL,
        model_service TEXT NOT NULL,
        model_id TEXT NOT NULL,
        protocol TEXT NOT NULL,
        upstream_base_url TEXT NOT NULL,
        relay_endpoint TEXT NOT NULL,
        status TEXT NOT NULL CHECK (status IN ('accepted', 'running', 'completed', 'failed', 'aborted')),
        failure_stage TEXT CHECK (failure_stage IN ('dispatch', 'gateway', 'adapter', 'model')),
        status_detail TEXT,
        output TEXT,
        trace_gap TEXT,
        accepted_at INTEGER NOT NULL,
        ended_at INTEGER,
        CHECK ((status = 'failed') = (failure_stage IS NOT NULL)),
        CHECK ((status IN ('failed', 'aborted')) = (status_detail IS NOT NULL)),
        CHECK ((status IN ('completed', 'failed', 'aborted')) = (ended_at IS NOT NULL))
    ) STRICT;
    CREATE TABLE blob (
        id TEXT PRIMARY KEY,
        byte_len INTEGER NOT NULL,
        media_type TEXT NOT NULL,
        created_at INTEGER NOT NULL
    ) STRICT;
    CREATE TABLE model_request (
        id TEXT PRIMARY KEY,
        run_id TEXT NOT NULL REFERENCES run(id),
        seq INTEGER NOT NULL,
        purpose TEXT NOT NULL,
        created_at INTEGER NOT NULL,
        UNIQUE (run_id, seq)
    ) STRICT;
    CREATE TABLE attempt (
        id TEXT PRIMARY KEY,
        model_request_id TEXT NOT NULL REFERENCES model_request(id),
        attempt_no INTEGER NOT NULL,
        method TEXT NOT NULL,
        path TEXT NOT NULL,
        state TEXT NOT NULL CHECK (state IN ('inFlight', 'completed', 'httpError', 'streamInterrupted', 'upstreamUnreachable')),
        request_blob TEXT NOT NULL REFERENCES blob(id),
        response_blob TEXT REFERENCES blob(id),
        recorded_at INTEGER NOT NULL,
        sent_at INTEGER,
        http_status INTEGER,
        ended_at INTEGER,
        usage_raw TEXT,
        usage_source TEXT,
        input_tokens INTEGER,
        cached_input_tokens INTEGER,
        output_tokens INTEGER,
        reasoning_tokens INTEGER,
        total_tokens INTEGER,
        error TEXT,
        UNIQUE (model_request_id, attempt_no)
    ) STRICT;
", "
    -- 票 44：上游以 failed／incomplete 终止的 Attempt 不记为完成；usage 原值、来源与各字段成对出现。
    -- SQLite 不能修改 CHECK，按官方步骤重建表并保留已有记录（attempt 不被其他表引用）。
    CREATE TABLE attempt_v3 (
        id TEXT PRIMARY KEY,
        model_request_id TEXT NOT NULL REFERENCES model_request(id),
        attempt_no INTEGER NOT NULL,
        method TEXT NOT NULL,
        path TEXT NOT NULL,
        state TEXT NOT NULL CHECK (state IN ('inFlight', 'completed', 'upstreamFailed', 'httpError', 'streamInterrupted', 'upstreamUnreachable')),
        request_blob TEXT NOT NULL REFERENCES blob(id),
        response_blob TEXT REFERENCES blob(id),
        recorded_at INTEGER NOT NULL,
        sent_at INTEGER,
        http_status INTEGER,
        ended_at INTEGER,
        usage_raw TEXT,
        usage_source TEXT,
        input_tokens INTEGER,
        cached_input_tokens INTEGER,
        output_tokens INTEGER,
        reasoning_tokens INTEGER,
        total_tokens INTEGER,
        error TEXT,
        UNIQUE (model_request_id, attempt_no),
        CHECK ((usage_raw IS NULL) = (usage_source IS NULL)),
        CHECK (usage_raw IS NOT NULL OR coalesce(input_tokens, cached_input_tokens, output_tokens,
            reasoning_tokens, total_tokens) IS NULL)
    ) STRICT;
    INSERT INTO attempt_v3 SELECT * FROM attempt;
    DROP TABLE attempt;
    ALTER TABLE attempt_v3 RENAME TO attempt;
", "
    -- 票 44 评审 R3：最终报告之外的累计 usage 快照另存，不与最终值相加；已有行的 usage 列仍是最终报告。
    ALTER TABLE attempt ADD COLUMN snapshot_raw TEXT;
    ALTER TABLE attempt ADD COLUMN snapshot_source TEXT
        CHECK ((snapshot_raw IS NULL) = (snapshot_source IS NULL));
    ALTER TABLE attempt ADD COLUMN snapshot_input_tokens INTEGER
        CHECK (snapshot_raw IS NOT NULL OR snapshot_input_tokens IS NULL);
    ALTER TABLE attempt ADD COLUMN snapshot_cached_input_tokens INTEGER
        CHECK (snapshot_raw IS NOT NULL OR snapshot_cached_input_tokens IS NULL);
    ALTER TABLE attempt ADD COLUMN snapshot_output_tokens INTEGER
        CHECK (snapshot_raw IS NOT NULL OR snapshot_output_tokens IS NULL);
    ALTER TABLE attempt ADD COLUMN snapshot_reasoning_tokens INTEGER
        CHECK (snapshot_raw IS NOT NULL OR snapshot_reasoning_tokens IS NULL);
    ALTER TABLE attempt ADD COLUMN snapshot_total_tokens INTEGER
        CHECK (snapshot_raw IS NOT NULL OR snapshot_total_tokens IS NULL);
", "
    -- 票 45：shell ToolCall（Host Tool Execution）。来源关联都按模型协议里的工具调用标识（call_id）：
    -- 中继在保存响应时登记该响应提出的调用（tool_call_proposal）；ToolCall 只能由已登记的提议产生；
    -- 首个携带其结果的模型请求记为 result_request_id。已结束的命令必有完整输出 Blob。
    CREATE TABLE tool_call_proposal (
        run_id TEXT NOT NULL REFERENCES run(id),
        model_call_id TEXT NOT NULL,
        model_request_id TEXT NOT NULL REFERENCES model_request(id),
        PRIMARY KEY (run_id, model_call_id)
    ) STRICT;
    CREATE TABLE tool_call (
        id TEXT PRIMARY KEY,
        run_id TEXT NOT NULL REFERENCES run(id),
        seq INTEGER NOT NULL,
        provider_call_id TEXT NOT NULL,
        model_call_id TEXT NOT NULL,
        tool TEXT NOT NULL,
        command TEXT NOT NULL,
        workspace_root TEXT NOT NULL,
        executor TEXT NOT NULL,
        supervisor_pid INTEGER,
        proposed_by TEXT NOT NULL REFERENCES model_request(id),
        result_request_id TEXT REFERENCES model_request(id),
        state TEXT NOT NULL CHECK (state IN ('running', 'exited', 'cancelled', 'notStarted', 'unknown')),
        exit_code INTEGER,
        detail TEXT,
        output_blob TEXT REFERENCES blob(id),
        requested_at INTEGER NOT NULL,
        ended_at INTEGER,
        UNIQUE (run_id, seq),
        UNIQUE (run_id, provider_call_id),
        UNIQUE (run_id, model_call_id),
        FOREIGN KEY (run_id, model_call_id) REFERENCES tool_call_proposal(run_id, model_call_id),
        CHECK ((state = 'exited') = (exit_code IS NOT NULL)),
        CHECK ((state IN ('notStarted', 'unknown')) = (detail IS NOT NULL)),
        CHECK ((state = 'running') = (ended_at IS NULL)),
        CHECK ((state IN ('exited', 'cancelled')) = (output_blob IS NOT NULL))
    ) STRICT;
", "
    -- 票 45：被信号终止的命令另存信号值（exit_code 按 128＋信号值记录）。
    ALTER TABLE tool_call ADD COLUMN signal INTEGER CHECK (signal IS NULL OR state = 'exited');
", "
    -- 票 45 评审 R2：Provider 的停止请求与命令的实际结局分开记录。不再有 cancelled 状态；stop_requested
    -- 只表示请求过停止，退出码／信号仍按实际记录。旧的 cancelled 行当时没有保存退出事实：改记 unknown
    -- 并保留其输出与「请求过停止」，不补造退出码。CHECK 不能修改，只能重建表：没有其他表引用 tool_call，
    -- 原表也没有另建索引，所以直接建新表、复制、删旧表、改名。
    CREATE TABLE tool_call_v7 (
        id TEXT PRIMARY KEY,
        run_id TEXT NOT NULL REFERENCES run(id),
        seq INTEGER NOT NULL,
        provider_call_id TEXT NOT NULL,
        model_call_id TEXT NOT NULL,
        tool TEXT NOT NULL,
        command TEXT NOT NULL,
        workspace_root TEXT NOT NULL,
        executor TEXT NOT NULL,
        supervisor_pid INTEGER,
        proposed_by TEXT NOT NULL REFERENCES model_request(id),
        result_request_id TEXT REFERENCES model_request(id),
        state TEXT NOT NULL CHECK (state IN ('running', 'exited', 'notStarted', 'unknown')),
        exit_code INTEGER,
        detail TEXT,
        output_blob TEXT REFERENCES blob(id),
        requested_at INTEGER NOT NULL,
        ended_at INTEGER,
        signal INTEGER CHECK (signal IS NULL OR state = 'exited'),
        stop_requested INTEGER NOT NULL DEFAULT 0 CHECK (stop_requested IN (0, 1)),
        UNIQUE (run_id, seq),
        UNIQUE (run_id, provider_call_id),
        UNIQUE (run_id, model_call_id),
        FOREIGN KEY (run_id, model_call_id) REFERENCES tool_call_proposal(run_id, model_call_id),
        CHECK ((state = 'exited') = (exit_code IS NOT NULL)),
        CHECK ((state IN ('notStarted', 'unknown')) = (detail IS NOT NULL)),
        CHECK ((state = 'running') = (ended_at IS NULL)),
        CHECK (state <> 'exited' OR output_blob IS NOT NULL),
        CHECK (state IN ('exited', 'unknown') OR output_blob IS NULL)
    ) STRICT;
    INSERT INTO tool_call_v7 (id, run_id, seq, provider_call_id, model_call_id, tool, command, workspace_root,
        executor, supervisor_pid, proposed_by, result_request_id, state, exit_code, detail, output_blob,
        requested_at, ended_at, signal, stop_requested)
    SELECT id, run_id, seq, provider_call_id, model_call_id, tool, command, workspace_root,
        executor, supervisor_pid, proposed_by, result_request_id,
        CASE state WHEN 'cancelled' THEN 'unknown' ELSE state END, exit_code,
        CASE state WHEN 'cancelled'
            THEN '迁移前的记录：Provider 请求停止后命令已结束，退出码与信号当时未保存'
            ELSE detail END,
        output_blob, requested_at, ended_at, signal, state = 'cancelled'
    FROM tool_call;
    DROP TABLE tool_call;
    ALTER TABLE tool_call_v7 RENAME TO tool_call;
"];
const P0_ROWS: &str = "
    INSERT INTO project VALUES ('p', 1);
    INSERT INTO workspace VALUES ('w', 'p', '/ws', 1);
    INSERT INTO session VALUES ('s', 'p', 1);
    INSERT INTO task VALUES ('t', 'p', 'w', 's', 1);
    INSERT INTO turn VALUES ('u', 's', 'hi', 1);
    INSERT INTO agent_instance VALUES ('a', 't', 'pi-sdk', 1);
    INSERT INTO run (id, task_id, turn_id, agent_instance_id, project_id, workspace_id, workspace_root,
      agent_provider, sdk_package, sdk_version, adapter_version, model_service, model_id, protocol,
      upstream_base_url, relay_endpoint, status, output, accepted_at, ended_at)
      VALUES ('r', 't', 'u', 'a', 'p', 'w', '/ws', 'pi-sdk', 'pkg', '1.4.0', '0.1.0', 'svc', 'm',
      'openai-responses', 'http://x/v1', 'http://y/runs/r/v1', 'completed', 'reply', 1, 9);
    INSERT INTO blob VALUES ('b', 2, 'application/json', 1), ('out', 8, 'text/plain; charset=utf-8', 3);
    INSERT INTO model_request VALUES ('q', 'r', 1, 'agent', 1), ('q2', 'r', 2, 'agent', 7);
    INSERT INTO attempt (id, model_request_id, attempt_no, method, path, state, request_blob,
      recorded_at, usage_raw, usage_source, input_tokens, output_tokens, total_tokens)
      VALUES ('at', 'q', 1, 'POST', '/responses', 'completed', 'b', 1, '{}', 'response.completed', 5, 3, 8);
    INSERT INTO tool_call_proposal VALUES ('r', 'call_1', 'q'), ('r', 'call_2', 'q');
    INSERT INTO tool_call (id, run_id, seq, provider_call_id, model_call_id, tool, command,
      workspace_root, executor, supervisor_pid, proposed_by, state, output_blob, requested_at, ended_at)
      VALUES ('tc1', 'r', 1, 'call_1|fc', 'call_1', 'bash', 'sleep 30', '/ws',
      'executionSupervisor', 7, 'q', 'cancelled', 'out', 3, 4);
    INSERT INTO tool_call (id, run_id, seq, provider_call_id, model_call_id, tool, command,
      workspace_root, executor, supervisor_pid, proposed_by, result_request_id, state, exit_code, signal,
      output_blob, requested_at, ended_at)
      VALUES ('tc2', 'r', 2, 'call_2|fc', 'call_2', 'bash', 'kill -9 $$', '/ws',
      'executionSupervisor', 7, 'q', 'q2', 'exited', 137, 9, 'out', 5, 6);
";
