import { expect, it } from 'vitest';
import { renderToString } from 'react-dom/server';
import { App, TITLE } from './App';
it('renders the title', () => { expect(renderToString(<App />)).toContain(TITLE); });
