import { Fragment, type ReactNode } from "react";

const INLINE = /(\*\*[^*]+\*\*|`[^`]+`|\[[^\]]+\]\([^)]+\))/g;

function inline(text: string): ReactNode[] {
  const nodes: ReactNode[] = [];
  let cursor = 0;
  for (const match of text.matchAll(INLINE)) {
    const index = match.index ?? 0;
    if (index > cursor) nodes.push(text.slice(cursor, index));
    const token = match[0];
    if (token.startsWith("**")) {
      nodes.push(<strong key={nodes.length}>{token.slice(2, -2)}</strong>);
    } else if (token.startsWith("`")) {
      nodes.push(
        <code className="md-code" key={nodes.length}>
          {token.slice(1, -1)}
        </code>,
      );
    } else {
      const link = /\[([^\]]+)\]\(([^)]+)\)/.exec(token);
      nodes.push(
        <a href={link?.[2]} target="_blank" rel="noreferrer" key={nodes.length}>
          {link?.[1]}
        </a>,
      );
    }
    cursor = index + token.length;
  }
  if (cursor < text.length) nodes.push(text.slice(cursor));
  return nodes;
}

function isTableRow(line: string): boolean {
  return /^\s*\|.*\|\s*$/.test(line);
}

function isTableSeparator(line: string): boolean {
  return /^\s*\|(\s*:?-{2,}:?\s*\|)+\s*$/.test(line);
}

function splitRow(line: string): string[] {
  return line
    .trim()
    .replace(/^\|/, "")
    .replace(/\|$/, "")
    .split("|")
    .map((cell) => cell.trim());
}

interface ChartData {
  title?: string;
  caption?: string;
  data?: Array<{ label: string; value: number }>;
}

function Chart({ raw }: { raw: string }) {
  let parsed: ChartData;
  try {
    parsed = JSON.parse(raw) as ChartData;
  } catch {
    return (
      <pre className="md-pre">
        <code>{raw}</code>
      </pre>
    );
  }
  const data = Array.isArray(parsed.data)
    ? parsed.data.filter(
        (item) => item && typeof item.label === "string" && typeof item.value === "number",
      )
    : [];
  if (data.length === 0) {
    return (
      <pre className="md-pre">
        <code>{raw}</code>
      </pre>
    );
  }
  const max = Math.max(...data.map((item) => item.value), 1);
  const ticks = [max, Math.round((max / 2) * 10) / 10, 0];
  return (
    <figure className="chart-card">
      {parsed.title && <figcaption className="chart-title">{parsed.title}</figcaption>}
      <div className="chart">
        <div className="chart-y">
          {ticks.map((tick, index) => (
            <span key={index}>{tick}</span>
          ))}
        </div>
        <div className="chart-plot">
          <div className="chart-grid">
            <i />
            <i />
            <i />
          </div>
          <div className="chart-bars">
            {data.map((item, index) => (
              <div className="chart-col" key={index}>
                <div className="chart-value">{item.value}</div>
                <div
                  className="chart-bar"
                  style={{ height: `${Math.max((item.value / max) * 100, 1)}%` }}
                />
              </div>
            ))}
          </div>
        </div>
      </div>
      <div className="chart-x">
        {data.map((item, index) => (
          <span title={item.label} key={index}>
            {item.label}
          </span>
        ))}
      </div>
      {parsed.caption && <figcaption className="chart-caption">{parsed.caption}</figcaption>}
    </figure>
  );
}

function startsBlockAt(lines: string[], index: number): boolean {
  const line = lines[index];
  if (!line.trim()) return true;
  if (/^\s*```/.test(line)) return true;
  if (/^\s*#{1,6}\s/.test(line)) return true;
  if (/^\s*[-*+]\s/.test(line)) return true;
  if (/^\s*\d+[.)]\s/.test(line)) return true;
  if (/^\s*>\s?/.test(line)) return true;
  if (isTableRow(line)) {
    return index + 1 < lines.length && isTableSeparator(lines[index + 1]);
  }
  return false;
}

export function Markdown({ text }: { text: string }) {
  const lines = text.replace(/\r\n/g, "\n").split("\n");
  const blocks: ReactNode[] = [];
  let index = 0;
  let key = 0;

  while (index < lines.length) {
    const line = lines[index];

    if (!line.trim()) {
      index += 1;
      continue;
    }

    const fence = /^\s*```(\S*)\s*$/.exec(line);
    if (fence) {
      const lang = fence[1];
      index += 1;
      const body: string[] = [];
      while (index < lines.length && !/^\s*```\s*$/.test(lines[index])) {
        body.push(lines[index]);
        index += 1;
      }
      index += 1;
      const code = body.join("\n");
      blocks.push(
        <Fragment key={key++}>
          {lang === "chart" ? (
            <Chart raw={code} />
          ) : (
            <pre className="md-pre">
              <code>{code}</code>
            </pre>
          )}
        </Fragment>,
      );
      continue;
    }

    if (isTableRow(line) && index + 1 < lines.length && isTableSeparator(lines[index + 1])) {
      const header = splitRow(line);
      index += 2;
      const rows: string[][] = [];
      while (index < lines.length && isTableRow(lines[index])) {
        rows.push(splitRow(lines[index]));
        index += 1;
      }
      blocks.push(
        <table className="table" key={key++}>
          <thead>
            <tr>
              {header.map((cell, cellIndex) => (
                <th key={cellIndex}>{inline(cell)}</th>
              ))}
            </tr>
          </thead>
          <tbody>
            {rows.map((row, rowIndex) => (
              <tr key={rowIndex}>
                {row.map((cell, cellIndex) => (
                  <td key={cellIndex}>{inline(cell)}</td>
                ))}
              </tr>
            ))}
          </tbody>
        </table>,
      );
      continue;
    }

    const heading = /^\s*(#{1,6})\s+(.*)$/.exec(line);
    if (heading) {
      const level = heading[1].length;
      blocks.push(
        <div className={`md-h md-h${level}`} key={key++}>
          {inline(heading[2])}
        </div>,
      );
      index += 1;
      continue;
    }

    const bullet = /^\s*[-*+]\s+(.*)$/.exec(line);
    const ordered = /^\s*\d+[.)]\s+(.*)$/.exec(line);
    if (bullet || ordered) {
      const isOrdered = Boolean(ordered);
      const items: string[] = [];
      while (index < lines.length) {
        const next = isOrdered
          ? /^\s*\d+[.)]\s+(.*)$/.exec(lines[index])
          : /^\s*[-*+]\s+(.*)$/.exec(lines[index]);
        if (!next) break;
        items.push(next[1]);
        index += 1;
      }
      const listItems = items.map((item, itemIndex) => <li key={itemIndex}>{inline(item)}</li>);
      blocks.push(
        isOrdered ? (
          <ol className="md-list" key={key++}>
            {listItems}
          </ol>
        ) : (
          <ul className="md-list" key={key++}>
            {listItems}
          </ul>
        ),
      );
      continue;
    }

    if (/^\s*>\s?/.test(line)) {
      const quote: string[] = [];
      while (index < lines.length && /^\s*>\s?/.test(lines[index])) {
        quote.push(lines[index].replace(/^\s*>\s?/, ""));
        index += 1;
      }
      blocks.push(
        <blockquote className="md-quote" key={key++}>
          {quote.map((item, itemIndex) => (
            <Fragment key={itemIndex}>
              {itemIndex > 0 && <br />}
              {inline(item)}
            </Fragment>
          ))}
        </blockquote>,
      );
      continue;
    }

    const paragraph: string[] = [];
    while (index < lines.length && !startsBlockAt(lines, index)) {
      paragraph.push(lines[index].trim());
      index += 1;
    }
    if (paragraph.length === 0) {
      paragraph.push(line.trim());
      index += 1;
    }
    blocks.push(
      <p key={key++}>
        {paragraph.map((item, itemIndex) => (
          <Fragment key={itemIndex}>
            {itemIndex > 0 && <br />}
            {inline(item)}
          </Fragment>
        ))}
      </p>,
    );
  }

  return <div className="md">{blocks}</div>;
}
