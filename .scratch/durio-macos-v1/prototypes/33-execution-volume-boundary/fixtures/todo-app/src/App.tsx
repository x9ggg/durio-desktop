import { useReducer, useState } from 'react';
import { reduce, type Todo } from './todo';
export const TITLE = 'Durio synthetic todo v1';
export function App() {
  const [todos, dispatch] = useReducer(reduce, [] as Todo[]);
  const [text, setText] = useState('');
  return (
    <main>
      <h1>{TITLE}</h1>
      <form onSubmit={(e) => { e.preventDefault(); if (text.trim()) { dispatch({ type: 'add', text: text.trim() }); setText(''); } }}>
        <input value={text} onChange={(e) => setText(e.target.value)} placeholder="What needs doing?" />
        <button type="submit">Add</button>
      </form>
      <ul>{todos.map((t) => (<li key={t.id}><label><input type="checkbox" checked={t.done} onChange={() => dispatch({ type: 'toggle', id: t.id })} />{t.text}</label><button onClick={() => dispatch({ type: 'remove', id: t.id })}>x</button></li>))}</ul>
    </main>
  );
}
