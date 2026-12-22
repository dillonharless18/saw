import { type Block, type Inline, type List, type Table, formatted } from "./replyFormat";

function Words({ parts }: { parts: readonly Inline[] }) {
  return parts.map((part, place) => {
    if ("text" in part) return part.text;
    if ("code" in part) return <code key={place}>{part.code}</code>;
    if ("bold" in part)
      return (
        <strong key={place}>
          <Words parts={part.bold} />
        </strong>
      );
    return (
      <em key={place}>
        <Words parts={part.italic} />
      </em>
    );
  });
}

function ListOf({ list }: { list: List }) {
  const items = list.items.map((item, place) => (
    <li key={place} value={item.number ?? undefined}>
      <Words parts={item.words} />
      {item.children.map((child, at) => (
        <ListOf key={at} list={child} />
      ))}
    </li>
  ));
  return list.ordered ? <ol>{items}</ol> : <ul>{items}</ul>;
}

function TableOf({ table }: { table: Table }) {
  return (
    <table>
      <thead>
        <tr>
          {table.header.map((cell, column) => (
            <th key={column} scope="col">
              <Words parts={cell} />
            </th>
          ))}
        </tr>
      </thead>
      <tbody>
        {table.rows.map((row, place) => (
          <tr key={place}>
            {row.map((cell, column) => (
              <td key={column}>
                <Words parts={cell} />
              </td>
            ))}
          </tr>
        ))}
      </tbody>
    </table>
  );
}

function RowAsLine({ row }: { row: readonly Inline[][] }) {
  return row.map((cell, column) => (
    <span key={column}>
      {column > 0 && " · "}
      <Words parts={cell} />
    </span>
  ));
}

function TableAsLines({ table }: { table: Table }) {
  return (
    <div className="reply-table-lines">
      <p>
        <strong>
          <RowAsLine row={table.header} />
        </strong>
      </p>
      {table.rows.map((row, place) => (
        <p key={place}>
          <RowAsLine row={row} />
        </p>
      ))}
    </div>
  );
}

function BlockOf({ block }: { block: Block }) {
  if ("paragraph" in block)
    return (
      <p>
        <Words parts={block.paragraph} />
      </p>
    );
  if ("heading" in block)
    return (
      <p className="reply-heading">
        <strong>
          <Words parts={block.heading} />
        </strong>
      </p>
    );
  if ("list" in block) return <ListOf list={block.list} />;
  if ("code" in block)
    return (
      <pre>
        <code>{block.code}</code>
      </pre>
    );
  if ("table" in block) return <TableOf table={block.table} />;
  return <TableAsLines table={block.wideTable} />;
}

export function FormattedReply({ text, arriving = false, quotable = false }: { text: string; arriving?: boolean; quotable?: boolean }) {
  const blocks = formatted(text, arriving);
  if (blocks.length === 0) return null;
  return (
    <div className="reply-words" data-quotable={quotable ? text : undefined}>
      {blocks.map((block, place) => (
        <BlockOf key={place} block={block} />
      ))}
    </div>
  );
}
