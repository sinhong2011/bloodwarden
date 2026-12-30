// Line icons use the same 24-unit grid in the header, sidebar and palette.
const paths = {
  start: 'M8 4l12 8-12 8z',
  keepass: 'M3 6a2 2 0 0 1 2-2h5l2 3h7a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2zM3 10h18',
  accounts: 'M16 8a4 4 0 1 1-8 0 4 4 0 1 1 8 0M4 21v-2a6 5 0 0 1 6-5h4a6 5 0 0 1 6 5v2',
  palette: 'M3 6a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2zM7 9l3 3-3 3m6 0h4',
  generator: 'M3 6h2c6 0 7 12 13 12h3m-3-3 3 3-3 3M3 18h2q2 0 4-3m6-6q1-3 4-3h2m-3-3 3 3-3 3',
  browser: 'M2 6a2 2 0 0 1 2-2h16a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2zM2 9h20M6 6.5h.01M9 6.5h.01',
  transfers: 'M3 7h17m-4-4 4 4-4 4M21 17H4m4-4-4 4 4 4',
  shortcuts: 'M4 5h16a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V7a2 2 0 0 1 2-2M6 9h.1m3.9 0h.1m3.9 0h.1m3.9 0h.1M6 12h.1m3.9 0h.1m3.9 0h.1m3.9 0h.1M8 15h8',
  cli: 'M4 6l6 6-6 6m9 0h7',
  build: 'M8 6l-6 6 6 6m8-12 6 6-6 6M14 4l-4 16',
  menu:'M3 6h18M3 12h18M3 18h18', search:'M17 10a7 7 0 1 1-14 0 7 7 0 1 1 14 0m-2 5 6 6',
  light:'M17 12a5 5 0 1 1-10 0 5 5 0 1 1 10 0M12 2v2m0 16v2M2 12h2m16 0h2M5 5l1.4 1.4m11.2 11.2L19 19M5 19l1.4-1.4M17.6 6.4L19 5',
  dark:'M20 15A9 9 0 0 1 9 4a9 9 0 1 0 11 11z',
  translate:'M2 5h12M8 2v3M5 8c2 4 4 5 6 6m1-9c-.5 4-4 9-9 12m9 4 5-13 5 13m-8-4h6',
  copy:'M10 9h9a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2h-9a2 2 0 0 1-2-2v-9a2 2 0 0 1 2-2M15 5V4a2 2 0 0 0-2-2H5a2 2 0 0 0-2 2v9a2 2 0 0 0 2 2',
  file:'M5 3h9l5 5v13H5zM14 3v6h5M9 13h6M9 17h4',
  up:'M12 20V4m-7 7 7-7 7 7', arrow:'M4 12h16m-6-6 6 6-6 6',
  down:'M6 9l6 6 6-6', close:'M5 5l14 14M5 19 19 5',
  zoom:'M15 4h5v5M4 9V4h5M15 20h5v-5M4 15v5h5',
  info:'M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0M12 11v5M12 8h.01',
  warning:'M12 3 2 20h20L12 3zm0 6v4m0 3h.01',
  external:'M8 16 19 5M9 5h10v10',
}
export function icon(name) {
  if (!paths[name]) throw Error('Unknown icon ' + name)
  return `<svg class="icon ${name}" width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="${paths[name]}"/></svg>`
}
