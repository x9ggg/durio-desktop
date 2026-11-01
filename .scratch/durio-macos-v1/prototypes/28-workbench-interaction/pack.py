"""Build the throwaway, offline HTML from the inspectable source files."""
from pathlib import Path
import re

root = Path(__file__).resolve().parent
html = (root / 'index.html').read_text()
html = re.sub(r'<link rel="stylesheet" href="([^"]+)">',
              lambda m: '<style>\n' + (root / m[1]).read_text() + '\n</style>', html)
html = re.sub(r'<script src="([^"]+)"></script>',
              lambda m: '<script>\n' + (root / m[1]).read_text().replace('</script', '<\\/script') + '\n</script>', html)
html = html.replace('<html lang=', '<html data-standalone="true" lang=')
html = re.sub(r"@import url\('https://fonts\.googleapis\.com/[^']+'\);", '', html)
(root / 'demo.html').write_text(html)
print(f'demo.html: {len(html.encode()):,} bytes; all scripts and styles inline')
