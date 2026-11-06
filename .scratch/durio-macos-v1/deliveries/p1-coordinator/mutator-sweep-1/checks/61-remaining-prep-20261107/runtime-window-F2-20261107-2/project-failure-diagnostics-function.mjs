export function failureDiagnostics(output, parser) {
  const lines = output.replace(/\x1b\[[0-9;]*m/g, '').split(/\r?\n/);
  const diagnostics = {};
  const observe = (name, text) => {
    diagnostics[name] = Object.hasOwn(diagnostics, name) ? null : text;
  };
  for (let i = 0; i < lines.length; i++) {
    if (parser === 'tap') {
      const failed = lines[i].match(/^(\s*)not ok \d+(?: -)? (.+)$/);
      if (!failed || lines[i + 1] !== `${failed[1]}  ---`) continue;
      const end = lines.indexOf(`${failed[1]}  ...`, i + 2);
      if (end === -1) continue;
      const body = lines.slice(i + 2, end);
      const errorAt = body.findIndex((line) => /^\s+error:/.test(line));
      if (errorAt === -1) continue;
      const field = body[errorAt].match(/^(\s+)error:\s*(.*)$/);
      if (!/^[|>]/.test(field[2])) observe(failed[2], field[2]);
      else {
        let stop = errorAt + 1;
        while (stop < body.length && (body[stop].trim() === '' || body[stop].match(/^\s*/)[0].length > field[1].length))
          stop++;
        observe(failed[2], body.slice(errorAt + 1, stop).join('\n'));
      }
    } else if (parser === 'cargo') {
      // libtest's captured failure sections bind the panic to a named test. Interleaved --nocapture
      // stderr cannot prove ownership and deliberately supplies no comparison diagnostics.
      const section = lines[i].match(/^---- (.+) stdout ----$/);
      if (!section) continue;
      let end = i + 1;
      while (end < lines.length && !/^(?:---- .+ stdout ----|failures:|successes:|test result:)/.test(lines[end]))
        end++;
      const body = lines.slice(i + 1, end);
      const panic = body.findIndex(
        (line) => line.startsWith(`thread '${section[1]}'`) && line.includes(' panicked at '),
      );
      if (panic === -1) continue;
      const message = body.slice(panic + 1);
      const note = message.findIndex((line) => /^(?:note:|stack backtrace:)/.test(line));
      observe(section[1], (note === -1 ? message : message.slice(0, note)).join('\n'));
    }
  }
  return diagnostics;
}
