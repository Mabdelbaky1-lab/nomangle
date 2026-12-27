// check.mjs: the rules of docs/core.md a second time, written from that text: chapters 2 to 4, 6 to 10 and 11.3. (Not here: writing the workbook, the last check, answers
// after the next save, the list in groups, damage, backup.) It also shows how to read the files.      Run with Node 26, no packages:
//      node check.mjs              compares files 1 to 10, 16 and 18 here
//      node check.mjs more.gz      compares a file made by ../reference/make_vectors.py --more or ../reference/books.py
import { readFileSync } from 'node:fs'
import { isDeepStrictEqual } from 'node:util'
import { createHash } from 'node:crypto'
import { crc32, deflateRawSync, gunzipSync, inflateRawSync } from 'node:zlib'

const load = name => JSON.parse(readFileSync(new URL(name, import.meta.url), 'utf8'))
const lines = file => gunzipSync(readFileSync(file)).toString('utf8').split('\n').slice(1).filter(Boolean).map(l => JSON.parse(l)), here = name => new URL(name, import.meta.url)
const tables = load('1-letters.json').tables
class Refused extends Error { constructor(code, facts = {}) { super(code); this.code = code; this.facts = facts } }
const mostCommon = (list, tie) => {                                  // the most frequent one. tie(a, b): a is better
  const count = new Map()
  for (const x of list) count.set(x, (count.get(x) ?? 0) + 1)
  return [...count].reduce((a, b) => b[1] > a[1] || b[1] === a[1] && tie(b[0], a[0]) ? b : a)[0]
}
const higher = (a, b) => a > b, atEdge = /^\p{White_Space}|\p{White_Space}$/u

// ---------------------------------------------------------------- chapter 2: letters

const inside = (data, ...bytes) => bytes.every((b, i) => data[i] === b)
function lineOf(data, place) {
  let line = 1
  for (let i = 0; i < place; i++) if (data[i] === 10 && data[i - 1] !== 13 || data[i] === 13) line++
  return line
}
function findKind(data) {
  if (inside(data, 0x50, 0x4b, 3, 4) || inside(data, 0xd0, 0xcf, 0x11, 0xe0)) throw new Refused('not-csv', { what: 'an Excel workbook or another packed file' })
  if (inside(data, 0x25, 0x50, 0x44, 0x46, 0x2d)) throw new Refused('not-csv', { what: 'a PDF' })
  const start = data.subarray(inside(data, 0xef, 0xbb, 0xbf) ? 3 : 0, 200).toString('latin1').replace(/^[ \t\r\n]+/, '').toLowerCase()
  if (/^(<!doctype|<html|<\?xml|<table)/.test(start)) throw new Refused('not-csv', { what: 'a web page or an XML file' })
}
const isUtf8 = data => { try { return new TextDecoder('utf-8', { fatal: true, ignoreBOM: true }).decode(data) } catch { return null } }
function utf8Parts(data) {                                           // -> place of the first bad byte, how many bytes from 80 up are fine
  let first = -1, good = 0
  for (let i = 0; i < data.length;) {
    const n = data[i] < 0x80 ? 1 : data[i] >= 0xc2 && data[i] < 0xe0 ? 2 : data[i] >= 0xe0 && data[i] < 0xf0 ? 3 : data[i] >= 0xf0 && data[i] < 0xf5 ? 4 : 0
    if (n === 1) { i++; continue }
    if (n && i + n <= data.length && isUtf8(data.subarray(i, i + n)) !== null) { good += n; i += n } else { if (first < 0) first = i; i++ }
  }
  return [first, good]
}
function findLetters(data, system) {
  if (inside(data, 0xef, 0xbb, 0xbf)) return ['utf-8', 'efbbbf', 'mark']
  if (inside(data, 0xff, 0xfe)) return ['utf-16le', 'fffe', 'mark']
  if (inside(data, 0xfe, 0xff)) return ['utf-16be', 'feff', 'mark']
  if (data.includes(0)) throw new Refused('zero-bytes')
  const [first, good] = utf8Parts(data)
  if (first < 0) return ['utf-8', '', 'valid']
  if (good * 2 > data.filter(b => b >= 0x80).length) throw new Refused('letters-mixed', { line: lineOf(data, first) })
  let beside = 0, alone = 0, arabic = 0
  const letter = b => b >= 65 && b <= 90 || b >= 97 && b <= 122
  for (let i = 0; i < data.length;) {
    if (data[i] < 0x80) { i++; continue }
    let end = i
    while (end < data.length && data[end] >= 0x80) end++
    if (letter(data[i - 1]) || letter(data[end])) beside += end - i
    else if (end - i > 1) for (let k = i; k < end; k++) { alone++; if (/[\u0600-\u06ff]/.test(tables['windows-1256'][data[k]] ?? '')) arabic++ }
    i = end
  }
  if (alone > beside && arabic * 10 >= alone * 9) return ['windows-1256', '', 'guess']
  if (system in tables && (system !== 'windows-1256' || !beside)) return [system, '', 'guess']
  return ['windows-1252', '', 'guess']
}
function decode(data, letters) {
  if (letters in tables) return [...data].map((b, i) => tables[letters][b] ?? (() => { throw new Refused('letters-broken', { letters, line: lineOf(data, i) }) })()).join('')
  if (letters === 'utf-8') { const text = isUtf8(data); if (text === null) throw new Refused('letters-broken', { letters, line: lineOf(data, utf8Parts(data)[0]) }); return text }
  let text = ''
  for (let i = 0; i < data.length; i += 2) text += i + 1 < data.length ? String.fromCharCode(letters === 'utf-16le' ? data[i] | data[i + 1] << 8 : data[i] << 8 | data[i + 1]) : '\ud800'
  const bad = text.search(/\p{Cs}/u)
  if (bad >= 0) throw new Refused('letters-broken', { letters, line: text.slice(0, bad).split(/\r\n|\r|\n/).length })
  return text
}
function readText(data, system) {
  if (!data.length) throw new Refused('empty')
  findKind(data)
  const [letters, mark, how] = findLetters(data, system), text = decode(data.subarray(mark.length / 2), letters)
  if (!text) throw new Refused('empty')
  if (text.includes('\0')) throw new Refused('zero-bytes')
  return { letters, mark, how, text }
}

// ---------------------------------------------------------------- chapter 3: rows and fields

function readRows(text, sep, firstLine = 1) {                        // -> [{fields, end}]
  const { rows, line } = rowsBeforeOpenQuote(text, sep, Infinity, firstLine)
  if (line) throw new Refused('open-quote', { line })
  return rows
}
function rowsBeforeOpenQuote(text, sep, limit, firstLine = 1) {      // -> the rows, and the line of the quote behind them that is never closed
  const rows = []
  let i = 0, fields = [], line = firstLine
  while (i < text.length || fields.length) {
    const from = i
    if (text[i] === '"') {
      for (i++; ; i += 2) {
        i = text.indexOf('"', i)
        if (i < 0) return { rows, line }
        if (text[i + 1] !== '"') { i++; break }
      }
    }
    while (i < text.length && text[i] !== sep && text[i] !== '\r' && text[i] !== '\n') i++
    fields.push(text.slice(from, i))
    line += (text.slice(from, i).match(/\r\n|\r|\n/g) ?? []).length
    if (i < text.length && text[i] === sep) { i++; if (i === text.length) { fields.push(''); rows.push({ fields, end: '' }); return { rows } } continue }
    const end = text.startsWith('\r\n', i) ? '\r\n' : text[i] ?? ''
    i += end.length; line++
    rows.push({ fields, end }); fields = []
    if (rows.length >= limit) break
  }
  return { rows }
}
const textOf = raw => raw.length > 1 && raw[0] === '"' && raw.at(-1) === '"' && !raw.slice(1, -1).replaceAll('""', '').includes('"') ? raw.slice(1, -1).replaceAll('""', '"') : raw
function findSeparator(text) {
  let best = null
  const found = {}
  for (const [place, sep] of ['\t', ';', ',', '|'].entries()) {
    const before = rowsBeforeOpenQuote(text, sep, 200), rows = before.rows.filter(r => r.fields.length > 1 || r.fields[0])
    const counts = rows.map(r => r.fields.length), torn = rows.filter(r => r.fields.some(f => f[0] === '"' && textOf(f) === f)).length
    if (!counts.length) continue
    const n = mostCommon(counts, higher)
    if (n < 2) continue
    const everywhere = counts[0] > 1 && counts.filter(c => c > 1).length * 10 >= counts.length * 9      // in the first row, and in nine of ten
    found[sep] = [before.line ? 0 : 1, torn * 10 > rows.length ? 0 : 1, counts.filter(c => c === n).length / counts.length, sep === '\t' ? 1 : 0, n, -place, sep, everywhere]
  }
  if (found[',']) {                                                  // 12,50;13,20
    const first = text.split(/\r\n|\r|\n/).slice(0, 200).map(l => l.replace(/"[^"]*"/g, '')).join('\n')
    if (Object.values(found).some(f => f[6] !== ',' && (f[2] >= found[','][2] || f[7])) && !/(^|[^0-9]),|,([^0-9]|$)/.test(first)) delete found[',']
  }
  for (const f of Object.values(found)) for (let k = 0; !best || k < 6; k++) { if (!best || f[k] > best[k]) { best = f; break } if (f[k] < best[k]) break }
  return best ? best[6] : ','
}
function split(text) {
  const own = /^sep=([,;\t|])(\r\n|\r|\n|$)/i.exec(text), prefix = own ? own[0] : '', rest = text.slice(prefix.length)
  const sep = own ? own[1] : findSeparator(rest)
  return { sep, prefix, rows: readRows(rest, sep, own?.[2] ? 2 : 1) }
}

// ---------------------------------------------------------------- chapter 4: number or text

function fifteen(value) {
  const [all, power] = Math.abs(value).toExponential(100).split('e'), digits = all.replace('.', ''), half = '5'.padEnd(digits.length - 15, '0')
  const up = digits.slice(15) > half || digits.slice(15) === half && digits[14] % 2 === 1      // an exact half goes to the even digit
  const n = String(BigInt(digits.slice(0, 15)) + (up ? 1n : 0n)), d = n.replace(/0+$/, '')
  return d ? [value < 0, d, +power + (n.length > 15 ? 1 : 0)] : [false, '0', 0]
}
const halves = (d, power) => power < 0 ? ['0', '0'.repeat(-power - 1) + d] : [d.slice(0, power + 1).padEnd(power + 1, '0'), d.slice(power + 1)]
function numberText(value, places) {
  const [minus, d, power] = fifteen(value), [whole, rest] = halves(d, power), tail = (d === '0' ? '' : rest).padEnd(places, '0')
  return (minus ? '-' : '') + whole + (tail && '.') + tail
}
function rounded(value, places) {
  const [minus, d, power] = fifteen(value), [whole, rest] = halves(d, power)
  const n = String(BigInt(whole + rest.slice(0, places).padEnd(places, '0')) + (rest[places] >= '5' ? 1n : 0n)).padStart(places + 1, '0')
  return (minus && /[1-9]/.test(n) ? '-' : '') + n.slice(0, n.length - places) + (places ? '.' + n.slice(n.length - places) : '')
}
function asNumber(text) {
  if (!/^-?(0|[1-9][0-9]{0,10})(\.[0-9]{1,15})?$/.test(text) || text.endsWith('\n') || /^-[0.]+$/.test(text) || text.replace(/[-.]/g, '').replace(/^0+/, '').length > 15) return null
  const places = (text.split('.')[1] ?? '').length
  return exact(text, places) ? [Number(text), places] : null
}
function exact(text, places) {                                       // like {:.*} in Rust: all digits of the double, not only 15
  let [, minus, whole, rest = ''] = /^(-?)([0-9]+)\.?([0-9]*)$/.exec(text)
  return places <= 100 && Number(text).toFixed(places) === minus + whole + (places ? '.' + rest : '')
}
const hasDigit = t => /\p{N}/u.test(t)
function formOf(texts) {                                             // [text, row] of a column below the titles -> {number, decimals, why, row}
  const filled = texts.filter(([t]) => t !== ''), numbers = []
  for (const [t, row] of filled) {
    const n = asNumber(t)
    if (n) numbers.push([t, n[1], row])
    else if (hasDigit(t) && t !== '-0') return { number: false, decimals: 0, why: /^[0-9]+$/.test(t) ? t[0] === '0' ? 'zeros' : 'long' : 'digits', row }
  }
  const text = (why, row = 0) => ({ number: false, decimals: 0, why, row })
  if (!numbers.length) return text(filled.length ? 'words' : 'empty')
  const places = numbers.map(n => n[1]), some = places.filter(p => p), least = Math.min(...some)
  const spelling = new Set(some).size > 1 && numbers.find(([t, p]) => p > least && t.endsWith('0'))
  if (spelling) return text('spelling', spelling[2])
  if (numbers.length * 5 < filled.length * 4) return text('words')
  const decimals = mostCommon(places, higher), wholes = numbers.filter(([t, , ]) => Number.isInteger(Number(t))).map(n => n[1])
  const mixed = new Set(places).size > 1 && (!numbers.some(([t, p]) => p && t.endsWith('0')) || wholes.length > 0 && mostCommon(wholes, higher) !== decimals)
  return { number: true, decimals, why: mixed ? 'mixed' : '', row: 0 }
}
const kinds = [t => /^\d{4}-\d\d-\d\d$/.test(t), t => /^\d{1,2}([/.-])\d{1,2}\1\d{4}$/.test(t), t => /^(\+[0-9]+|0[0-9]+|[0-9]{5,})$/.test(t)]
function title(first, below, form) {
  const texts = below.filter(t => t !== '')
  if (first === '' || !texts.length) return ''
  if (form.number) return asNumber(first) ? /^(19[0-9]{2}|20[0-9]{2}|2100)$/.test(first) ? '' : 'data' : 'title'
  const kind = kinds.find(k => texts.every(k))
  return !kind ? '' : kind(first) ? 'data' : 'title'
}
class Table {
  constructor(text) {
    Object.assign(this, split(text))
    this.text = this.rows.map(r => r.fields.map(textOf))
    this.width = this.text.reduce((n, r) => Math.max(n, r.length), 0)
    this.special = this.width === 1 ? /[,;\t|"\r\n]|^ | $|^sep=/i : new RegExp(`[${this.sep}"\\r\\n]|^ | $|^sep=`, 'i')      // 10.4: these need quotes
    if (this.rows.length > 1048576) throw new Refused('too-many-rows', { rows: this.rows.length })
    if (this.width > 16384) throw new Refused('too-many-columns', { columns: this.width })
    for (const [y, row] of this.text.entries()) for (const [x, t] of row.entries()) if (t.length > 32767 || (t.match(/\r\n|\r|\n/g) ?? []).length > 253) throw new Refused('text-too-long', { row: y + 1, column: x + 1 })
    this.head = this.text.findIndex(r => r.some(t => t))
    if (this.head < 0) this.head = 0
    const forms = () => Array.from({ length: this.width }, (_, c) => {
      const form = formOf(this.text.slice(this.head + 1).map((r, y) => [r[c] ?? '', this.head + y + 2])), first = this.text[this.head]?.[c] ?? ''
      return this.titles && /^[0-9]+$/.test(first) && (first[0] === '0' && first !== '0' || first.length > 15) ? { number: false, decimals: 0, why: first[0] === '0' ? 'zeros' : 'long', row: this.head + 1 } : form
    })
    this.titles = true; this.forms = forms()
    const votes = this.forms.map((f, c) => title(this.text[this.head]?.[c] ?? '', this.text.slice(this.head + 1).map(r => r[c] ?? ''), f))
    this.titles = !votes.includes('data') || votes.includes('title')
    if (!this.titles) this.head--
    this.forms = forms()
    this.put = this.text.map(r => r.map((t, c) => t === '' ? null : this.forms[c].number && asNumber(t) ? asNumber(t)[0] : t.replaceAll('\r\n', '\n')))
  }
  rightToLeft() {
    const arabic = t => (t.match(/[\u0600-\u06ff]/g) ?? []).length, latin = t => (t.match(/[A-Za-z]/g) ?? []).length
    const titles = this.titles ? this.text[this.head].filter(t => /\p{L}/u.test(t)) : []
    const all = this.text.flat().join('')
    return titles.filter(arabic).length * 2 > titles.length || arabic(all) > latin(all)
  }
  cells() {
    const out = [], number = d => d ? '0.' + '0'.repeat(d) : '0'
    this.put.forEach((row, y) => row.forEach((v, c) => {
      if (v === null) return
      const f = this.forms[c], bold = this.titles && y === this.head
      const form = bold && typeof v !== 'number' ? f.number ? f.why === 'mixed' ? 'General' : number(f.decimals) : '@' : typeof v === 'number' ? number(asNumber(this.text[y][c])[1]) : '@'
      out.push(bold ? [y + 1, c + 1, v, form, true] : [y + 1, c + 1, v, form])
    }))
    return out
  }
}
function sheetName(file) {
  let name = [...file.replace(/\.[^.]*$/, m => file === m ? m : '').replace(/[[\]:*?/\\'\0-\x1f]/g, ' ')].reduce((a, ch) => a.length + ch.length > 31 ? a + '\0' : a + ch, '').replace(/\0.*$/s, '').replace(/^\p{White_Space}+|\p{White_Space}+$/gu, '')
  return !name || name.toLowerCase() === 'history' ? 'CSV' : name
}

// ---------------------------------------------------------------- chapter 8: which row is which

const key = v => v === null || v === undefined ? '' : JSON.stringify(v)
const aCode = /^(\+?[0-9]+|(?=.*[0-9])(?=.*[A-Za-z:])[A-Za-z0-9:_\/.-]+)$/      // 0501234567, SKU-0014, 08:30: for the sign "length"
const barcode = /^-?[0-9]{12,}$/                                      // 12 digits and more, and nothing else
// the column that names every row differently, with texts or whole numbers, or -1. Empty rows do not count
const nameColumn = rows => {
  const some = rows.filter(r => r.some(v => v !== null && v !== undefined)), whole = v => typeof v === 'string' || Number.isInteger(v)
  const width = Math.max(0, ...some.map(r => r.length)), kind = v => typeof v + v
  for (let c = 0; c < width && some.length > 1; c++) if (some.every(r => whole(r[c])) && new Set(some.map(r => kind(r[c]))).size === some.length) return c
  return -1
}
function matchRows(oldRows, newRows, head) {                         // -> for every new row [old row, sure] or null, from 0
  const width = Math.max(0, ...oldRows.map(r => r.length), ...newRows.map(r => r.length))
  const olds = oldRows.map(r => Array.from({ length: width }, (_, c) => key(r[c]))), news = newRows.map(r => Array.from({ length: width }, (_, c) => key(r[c])))
  const pair = news.map(() => null), taken = olds.map(() => false)
  const take = (j, i, sure) => { pair[j] = [i, sure]; taken[i] = true }
  const same = (i, j) => olds[i].reduce((n, k, c) => n + (k !== '' && k === news[j][c]), 0), filled = r => r.filter(k => k !== '').length
  const half = (i, j) => same(i, j) * 2 >= Math.max(1, filled(olds[i]) - newRows[j].filter((v, c) => Array.isArray(v) && v[0] === 'e' && olds[i][c] !== '').length)      // errors do not count
  // 1. the same row
  const text = r => r.join('\u0001'), oldText = olds.map(text), newText = news.map(text)
  const single = (texts, rows) => { const n = count(rows.map(x => texts[x])); return new Map(rows.filter(x => n.get(texts[x]) === 1 && /[^\u0001]/.test(texts[x])).map(x => [texts[x], x])) }
  const span = (from, to) => Array.from({ length: Math.max(0, to - from) }, (_, x) => from + x)
  const between = (i, i2, j, j2, deep) => {                           // the old rows from i to before i2, the new ones from j to before j2
    while (i < i2 && j < j2 && oldText[i] === newText[j]) take(j++, i++, true)
    while (i < i2 && j < j2 && oldText[i2 - 1] === newText[j2 - 1]) take(--j2, --i2, true)
    if (i === i2 || j === j2 || deep === 32) return
    const there = single(oldText, span(i, i2)), both = [...single(newText, span(j, j2))].filter(([t]) => there.has(t)).map(([t, x]) => [there.get(t), x])
    const fixed = longestRise(both.map(p => p[0])).map(n => both[n])
    for (const [a, b] of fixed) take(b, a, true)
    if (fixed.length) [...fixed, [i2, j2]].reduce(([a, b], next) => { between(a + 1, next[0], b + 1, next[1], deep + 1); return next }, [i - 1, j - 1])
  }
  between(0, olds.length, 0, news.length, 0)
  const freeOld = () => span(0, olds.length).filter(i => !taken[i]), freeNew = () => span(0, news.length).filter(j => !pair[j])
  const left = single(oldText, freeOld())
  for (const [t, j] of single(newText, freeNew())) if (left.has(t)) take(j, left.get(t), true)
  const along = (j, step) => { const i = pair[j]?.[0] + step; if (j + step in news && i in olds && !pair[j + step] && !taken[i] && oldText[i] === newText[j + step]) take(j + step, i, true) }
  news.forEach((_, j) => along(j, 1)); news.forEach((_, j) => along(news.length - 1 - j, -1))
  const places = new Map()
  olds.forEach((r, i) => { if (!taken[i] && filled(r)) places.set(text(r), [...places.get(text(r)) ?? [], i]) })
  news.forEach((r, j) => { if (!pair[j] && places.get(text(r))?.length) take(j, places.get(text(r)).shift(), true) })
  // 2. the same name
  const name = nameColumn(oldRows.slice(head + 1))
  const named = () => {                                              // [new row, old row] with the same name
    const where = new Map(), often = count(news.map(r => r[name]))
    olds.forEach((r, i) => { if (i > head && !taken[i]) where.set(r[name], i) })
    return news.flatMap((r, j) => !pair[j] && r[name] !== '' && where.has(r[name]) && often.get(r[name]) === 1 ? [[j, where.get(r[name])]] : [])
  }
  const renamed = () => {                                            // everything is the same but the name
    const rest = r => r.filter((_, c) => c !== name), others = new Map()
    olds.forEach((r, i) => { if (!taken[i] && i > head) others.set(text(rest(r)), [...others.get(text(rest(r))) ?? [], i]) })
    return news.flatMap((r, j) => !pair[j] && filled(rest(r)) && others.get(text(rest(r)))?.length ? [[j, others.get(text(rest(r))).shift()]] : [])
  }
  if (name >= 0) {
    const all = renamed()
    const near = named().filter(([j, i]) => half(i, j)), way = l => l.reduce((n, [j, i]) => n + Math.abs(j - i), 0)
    if (all.length > near.length || all.length === near.length && way(all) < way(near)) for (const [j, i] of all) take(j, i, false)
    for (const [j, i] of named()) if (half(i, j)) take(j, i, true)
    for (const [j, i] of renamed()) take(j, i, false)
  }
  // 3. between two known neighbours
  for (let j = 0; j < news.length;) {
    if (pair[j]) { j++; continue }
    let last = j
    while (last < news.length && !pair[last]) last++
    const from = j ? pair[j - 1][0] : -1, to = last < news.length ? pair[last][0] : olds.length, count = last - j
    if (to - from - 1 === count && !taken.slice(from + 1, to).includes(true)) {
      for (let k = 0; k < count; k++) {
        const i = from + 1 + k, n = j + k, most = same(i, n), few = filled(olds[i]) <= 1 && filled(news[n]) <= 1 || !filled(news[n])
        if (!half(i, n) && !few) continue
        const alone = count <= 64 && !olds.slice(from + 1, to).some((_, x) => x !== k && same(from + 1 + x, n) >= most)
        take(n, i, few || alone && (most >= Math.max(2, filled(olds[i]) - 1) || name < 0 || olds[i][name] === news[n][name]))
      }
    }
    j = last
  }
  // 4. the most equal cells
  const free = olds.map((_, i) => i).filter(i => !taken[i]), at = new Map(), offers = []
  for (const i of free) olds[i].forEach((k, c) => { if (k !== '') at.set(c + ':' + k, [...at.get(c + ':' + k) ?? [], i]) })
  news.forEach((r, j) => {
    if (pair[j] || !filled(r)) return
    const lists = r.map((k, c) => k === '' ? [] : at.get(c + ':' + k) ?? []).filter(l => l.length).sort((a, b) => a.length - b.length)
    const some = new Set(lists.filter(l => l.length <= 64).flat())
    if (!some.size && lists.length) { const [l] = lists, x = l.findIndex(i => i >= j), m = x < 0 ? l.length : x; l.slice(Math.max(0, m - 100), m + 100).forEach(i => some.add(i)) }
    const best = [...some].map(i => [same(i, j), i]).sort((a, b) => b[0] - a[0] || Math.abs(a[1] - j) - Math.abs(b[1] - j) || a[1] - b[1])
    for (const [n, i] of best.slice(0, 8)) if (n * 2 >= filled(r) && half(i, j)) offers.push([n, Math.abs(i - j), j, i, best.filter(b => b[0] === n).length === 1 && best[0][0] === n])
  })
  offers.sort((a, b) => b[0] - a[0] || a[1] - b[1] || a[2] - b[2] || a[3] - b[3])
  for (const [, , j, i, alone] of offers) if (!pair[j] && !taken[i]) take(j, i, name < 0 && alone)
  // 5. the same name, though most of the row is new
  if (name >= 0) for (const [j, i] of named()) take(j, i, false)
  // an empty row: between its neighbours, and from elsewhere only when other rows were moved
  const known = news.flatMap((_, j) => pair[j] ? [[j, pair[j][0]]] : []), chain = longestRise(known.map(p => p[1])).map(n => known[n]), blanks = freeOld().filter(i => !filled(olds[i]))
  for (const anywhere of known.length > chain.length ? [false, true] : [false]) for (const j of freeNew().filter(j => !filled(news[j]))) {
    const above = chain.findLast(p => p[0] < j)?.[1] ?? -1, below = chain.find(p => p[0] > j)?.[1] ?? olds.length
    const n = blanks.findIndex(i => anywhere || i > above && i < below)
    if (n >= 0) take(j, blanks.splice(n, 1)[0], true)
  }
  // 6. nothing was typed: every column has its old values
  const column = (rows, c) => rows.map(r => r[c]).sort().join('\u0001')
  if (olds.length === news.length && taken.includes(false) && olds[0].every((_, c) => column(olds, c) === column(news, c)))
    news.forEach((_, j) => { if (!pair[j]) take(j, taken.indexOf(false), false) })
  // 7. rows seem to stand in another order: were they moved, or were cells typed?
  const weight = r => Math.max(1, filled(r)), others = (i, j) => olds[i].reduce((n, k, c) => n + (k !== news[j][c]), 0), sum = l => l.reduce((a, b) => a + b, 0)
  const price = pairs => {                                            // [the price, the price when a whole column is one step, was it one column]
    const kept = new Set(pairs.filter(p => p).map(p => p[0])), by = Array(Math.max(1, width)).fill(0)
    pairs.forEach((p, j) => { if (p && oldText[p[0]] !== newText[j]) news[j].forEach((k, c) => { by[c] += k !== olds[p[0]][c] }) })
    const full = Math.max(...by), total = sum(by) + Math.max(sum(pairs.map((p, j) => p ? 0 : weight(news[j]))), sum(olds.map((r, i) => kept.has(i) ? 0 : weight(r))))
    return [total, total - Math.max(full - 3, 0), full > 3 && full * 3 >= sum(by) * 2 && (name < 0 || by[name] === full)]
  }
  const few = (i, j) => filled(olds[i]) <= 1 && filled(news[j]) <= 1 || !filled(news[j]) || half(i, j), place = news.map((r, j) => j < olds.length ? [j, few(j, j)] : null)
  const order = pair.filter(p => p).map(p => p[0]), moved = order.length - longestRise(order).length
  let best = pair
  if (moved) {
    const sorted = name < 0 && moved >= 4 && inOrder(oldRows, order.filter(i => i > head), width)
    if (sorted) for (const rows of Map.groupBy(span(0, olds.length), i => oldText[i]).values()) {      // Excel keeps equal rows in their order
      const there = rows.map(i => pair.findIndex(p => p?.[0] === i)).sort((a, b) => a - b)
      if (rows.length > 1 && there[0] >= 0) there.forEach((j, n) => { pair[j] = [rows[n], pair[j][1]] })
    }
    const [cells, step] = price(pair), more = cells => 2 * Math.min(moved, 3) + Math.min(Math.max(moved - 3, 0), cells), limit = cells && !sorted ? step + more(step) : -1
    const oneColumn = pairs => { const [, cost, whole] = price(pairs); return whole && cost <= limit }
    if (oneColumn(place)) return place
    const guesses = span(0, pair.length).filter(j => pair[j] && !pair[j][1]), rest = pair.filter(p => p?.[1]).map(p => p[0])
    if (guesses.length === 1 && rest.every((i, n) => !n || rest[n - 1] < i)) pair[guesses[0]] = null            // one guess alone does not move a row
    const most = price(pair)[0] + (name < 0 && !sorted ? more(cells) : 0), named = (i, j) => name >= 0 && olds[i][name] !== '' && olds[i][name] === news[j][name]
    const way = cheapest(oldText, newText, (i, j) => (oldText[i] === newText[j] || few(i, j) || named(i, j)) && others(i, j) < weight(olds[i]) + weight(news[j]) ? others(i, j) * (one + 1) : Infinity,
      i => weight(olds[i]) * one, j => weight(news[j]) * one, limit >= 0 ? Math.max(most, limit) + news.length : most)
    if (way && (price(way)[0] <= most || oneColumn(way))) {
      const kept = new Set(way.filter(p => p).map(p => p[0])), went = new Set(olds.map((r, i) => !kept.has(i) && filled(r) > 1 ? oldText[i] : null))
      if (!way.some((p, j) => !p && went.has(newText[j]))) best = way
    }
  }
  // 8. or does every row stand where it stood?
  return price(place)[0] < price(best)[0] ? place : best
}
function inOrder(rows, order, width) {                               // are the old rows in the order of a column now, and were not before?
  const rank = v => v === null || v === undefined ? [2, 0] : typeof v === 'number' ? [0, v] : [1, (typeof v === 'string' ? v : v === true ? 'True' : v === false ? 'False' : String(v)).toLowerCase()]
  const by = (a, b) => a[0] - b[0] || (a[1] < b[1] ? -1 : a[1] > b[1] ? 1 : 0)
  return span2(width).some(c => {
    const now = order.map(i => rank(rows[i][c])), before = [...order].sort((a, b) => a - b).map(i => rank(rows[i][c]))
    return [1, -1].some(way => { const rises = l => l.every((v, n) => !n || v[0] === 2 || by(l[n - 1], v) * way <= 0); return now.some(v => by(v, now[0])) && rises(now) && !rises(before) })
  })
}
const one = 2 ** 26                                                  // the price in the upper digits, the different cells in the lower ones: of equally cheap ways the one with fewer
const span2 = n => Array.from({ length: n }, (_, x) => x)
function cheapest(a, b, pay, goes, comes, most) {                     // the cheapest way from the old rows to the new ones without moving a row, or null
  let top = 0, end = 0
  while (top < Math.min(a.length, b.length) && a[top] === b[top]) top++
  while (end < Math.min(a.length, b.length) - top && a.at(-1 - end) === b.at(-1 - end)) end++
  const m = a.length - top - end, n = b.length - top - end, wide = Math.min(64, most), low = Math.min(0, n - m) - wide, high = Math.max(0, n - m) + wide
  if (m * (high - low + 1) > 4000000) return null
  const costs = Array.from({ length: m + 1 }, () => new Map()), cost = (i, j) => costs[i]?.get(j) ?? Infinity, choices = (i, j) => [
    [i < m && j < n ? pay(top + i, top + j) + cost(i + 1, j + 1) : Infinity, 1, 1], [i < m ? goes(top + i) + cost(i + 1, j) : Infinity, 1, 0], [j < n ? comes(top + j) + cost(i, j + 1) : Infinity, 0, 1]]
  for (let i = m; i >= 0; i--) for (let j = Math.min(n, i + high); j >= Math.max(0, i + low); j--) costs[i].set(j, i === m && j === n ? 0 : Math.min(...choices(i, j).map(c => c[0])))
  const pairs = b.map((_, j) => j < top ? [j, true] : j >= top + n ? [a.length - b.length + j, true] : null)
  for (let i = 0, j = 0; i < m || j < n;) {
    const [, down, right] = choices(i, j).find(c => c[0] === cost(i, j))
    if (down && right) pairs[top + j] = [top + i, true]
    i += down; j += right
  }
  return pairs
}

// ---------------------------------------------------------------- chapter 9: what a changed cell becomes

const isDay = n => Number.isInteger(n) && n >= 18264 && n <= 73415
const two = n => String(n).padStart(2, '0')
function dayText(serial) {                                           // 46380.5 -> 2026-12-24 12:00
  const seconds = Number(rounded(serial * 86400, 0)), day = Math.floor(seconds / 86400), rest = seconds % 86400
  const clock = `${two(Math.floor(rest / 3600))}:${two(Math.floor(rest / 60) % 60)}` + (rest % 60 ? ':' + two(rest % 60) : '')
  if (day === 0 && rest) return clock
  if (day < 61 || day >= 2958466) return null
  const text = new Date(Date.UTC(1899, 11, 30) + day * 864e5).toISOString().slice(0, 10)
  return rest ? `${text} ${clock}` : text
}
const realDay = (y, m, d) => m >= 1 && m <= 12 && d >= 1 && d <= (y < 1700 ? 30 : new Date(Date.UTC(y, m, 0)).getUTCDate())
const eastern = /[\u0660-\u0669\u06f0-\u06f9]/, toWestern = t => t.replace(/[\u0660-\u0669\u06f0-\u06f9]/g, d => d.charCodeAt(0) & 15).replaceAll('\u066b', '.').replaceAll('\u066c', ',')
const hiddenSigns = /[\0-\x08\x0b-\x1f\x7f\u00ad\u061c\u200b\u200e\u200f\u202a-\u202e\u2060-\u2069\ufeff]|^[\u00a0\u2007\u202f]+|[\u00a0\u2007\u202f]+$/g
const visible = t => t.replace(hiddenSigns, ''), hiddenIn = t => visible(t) !== t
const often = list => mostCommon(list, higher)
const isoDay = /^(\d{4})-(0[1-9]|1[0-2])-(0[1-9]|[12]\d|3[01])$/, compactDay = /^(19\d\d|20\d\d)(0[1-9]|1[0-2])(0[1-9]|[12]\d|3[01])$/, signDay = /^(\d\d?)([/.-])(\d\d?)\2(\d{4})$/

class Facts {                                                        // 9.1
  constructor(table, c) {
    const form = table.forms[c], texts = table.text.slice(table.head + 1).map(r => r[c] ?? '').filter(t => t)
    const any = f => texts.some(f), most = l => l.length > 0 && l.length * 10 >= texts.length * 9
    const numbers = texts.map(t => [t, ...asNumber(t) ?? []]).filter(n => n.length > 1), digits = texts.filter(t => /^[0-9]+$/.test(t))
    const wholes = numbers.filter(n => Number.isInteger(n[1])).map(n => n[2]), points = numbers.filter(n => n[2]), places = points.map(n => n[2])
    this.number = form.number; this.spelling = form.why === 'spelling'; this.words = new Set(texts.filter(t => !asNumber(t)))
    this.decimals = !points.length ? form.decimals : new Set(places).size === 1 || points.some(n => n[0].endsWith('0')) ? often(places) : 0
    this.whole = wholes.length ? often(wholes) : form.decimals
    this.mostPlaces = Math.max(0, ...places); this.biggest = Math.max(0, ...numbers.map(n => Math.abs(n[1])))
    const days = numbers.filter(n => isDay(n[1])).length
    this.holdsDays = days > 0 && days * 10 >= (form.number ? numbers : texts).length
    this.zeros = digits.some(t => t[0] === '0' && t.length > 1)
    const lengths = digits.map(t => t.length), fixed = new Set(lengths).size === 1 && lengths[0] >= 5 && (form.number ? lengths.length >= 10 && lengths.length === numbers.length : lengths.length >= 2)
    this.length = this.zeros || fixed ? often(lengths) : 0
    this.plus = !any(t => /^\+[0-9]+$/.test(t)) ? '' : digits.length ? 'some' : 'all'
    this.someMark = any(t => t[0] === "'"); this.mark = this.someMark && texts.every(t => t[0] === "'")
    this.plain = !texts.length || digits.length + numbers.length > 0; this.point = !texts.length || points.length > 0; this.minus = !texts.length || any(t => /^[-(]/.test(t))
    this.brackets = any(t => /^\([0-9][0-9.,]*\)$/.test(t)) && !any(t => t[0] === '-')
    const forms = re => texts.map(t => re.exec(t)).filter(Boolean).map(m => (m[1] ?? '').length)
    const comma = forms(/^-?(?:[0-9]+|[0-9]{1,3}(?:\.[0-9]{3})+),([0-9]+)$/), grouped = forms(/^-?[0-9]{1,3}(?:,[0-9]{3})+(?:\.([0-9]+))?$/)
    this.comma = !form.number && comma.length > points.length ? often(comma) : null
    this.grouped = grouped.length && this.comma === null && !numbers.some(n => Math.abs(n[1]) >= 1000) ? often(grouped) : null
    this.trueWords = [['TRUE', 'FALSE'], ['true', 'false'], ['True', 'False']].find(w => any(t => w.includes(t))) ?? null
    const signs = texts.map(t => signDay.exec(t)).filter(Boolean), first = Math.max(...signs.map(m => +m[1])), second = Math.max(...signs.map(m => +m[3]))
    this.date = most(texts.filter(t => isoDay.test(t))) ? 'iso' : most(texts.filter(t => compactDay.test(t))) ? 'compact' :
      most(signs) && new Set(signs.map(m => m[2])).size === 1 && first > 12 !== second > 12 ? { dayFirst: first > 12, sign: signs[0][2], two: signs.every(m => m[1].length + m[3].length === 4) } : null
    const years = texts.map(t => this.year(t)).filter(Boolean)
    this.years = years.length ? [Math.min(...years), Math.max(...years)] : null
    this.western = any(t => /[0-9]/.test(t)) && !any(t => eastern.test(t)); this.equals = any(t => t[0] === '=')
    const some = f => any(f) && texts.filter(f).length * 10 >= texts.length
    this.hidden = some(hiddenIn); this.edges = some(t => atEdge.test(t))
    const codes = texts.filter(t => aCode.test(t)).map(t => t.length), usual = codes.length >= 3 && codes.length * 2 >= texts.length ? often(codes) : 0
    this.usual = usual > 4 && codes.filter(n => n === usual).length * 10 >= codes.length * 9 ? usual : 0
    this.short = this.number || texts.length >= 3 && !any(t => barcode.test(t))
    const fields = table.rows.slice(table.rows.length === 1 ? 0 : table.head + 1).map(r => r.fields[c]).filter(f => f !== undefined), more = (l, f) => l.length ? l.filter(f).length * 2 > l.length : null
    this.emptyQuoted = more(fields.filter(f => f === '' || f === '""'), f => f); this.quoted = more(fields.filter(f => f !== '' && f !== '""' && !table.special.test(textOf(f))), f => f[0] === '"')
  }
  year(t) { const m = !this.date ? null : this.date === 'iso' ? isoDay.exec(t)?.[1] : this.date === 'compact' ? compactDay.exec(t)?.[1] : signDay.exec(t)?.[4]; return m ? +m : null }
  noDay(t) {                                                         // 9.3, line 7
    if (!this.date || this.date === 'compact' || this.words.has(t)) return false
    if (this.date === 'iso') { const m = isoDay.exec(t); return !m || !realDay(+m[1], +m[2], +m[3]) }
    const m = signDay.exec(t), [d, mo] = m ? this.date.dayFirst ? [+m[1], +m[3]] : [+m[3], +m[1]] : []
    return !m || m[2] !== this.date.sign || !realDay(+m[4], mo, d) || this.date.two && t.length < 10
  }
  tidy(t) {                                                          // the day that was probably meant, in the form of the column
    const i = /^(\d{4})-(\d\d?)-(\d\d?)$/.exec(t), m = signDay.exec(t), [y, mo, d] = i ? i.slice(1) : m && this.date.sign ? this.date.dayFirst ? [m[4], m[3], m[1]] : [m[4], m[1], m[3]] : []
    return y && realDay(+y, +mo, +d) ? this.inForm(`${y}-${two(+mo)}-${two(+d)}`) : null
  }
  inForm(iso) {
    if (!iso || iso.length !== 10 || !this.date || this.date === 'iso') return iso
    const [y, m, d] = iso.split('-'), part = p => this.date.two ? p : String(+p)
    return this.date === 'compact' ? y + m + d : [...this.date.dayFirst ? [part(d), part(m)] : [part(m), part(d)], y].join(this.date.sign)
  }
}
function numbersIn(text) {                                           // 9.2, line 6
  let t = toWestern(visible(text)).replace(/[\p{White_Space}$\u00a3\u00a5\u20ac\u20c0\u20c1\ufdfc]/gu, '').replace(/^'/, '').replace(/^\((.*)\)$/, '-$1')
  const percent = t.endsWith('%'), out = new Set()
  if (percent) t = t.slice(0, -1)
  for (const s of [t.replaceAll(',', ''), t.replaceAll('.', '').replaceAll(',', '.')])
    if (/^[+-]?([0-9]+(\.[0-9]*)?|\.[0-9]+)(e[+-]?[0-9]+)?$/i.test(s) && Number.isFinite(+s)) out.add(fifteen(percent ? s / 100 : +s).join())
  return out
}
function decide(cell, f, old, title, shift) {                        // an answer never jumps over a question: what we suggest must pass the rules as if it had been typed
  const first = decideOnce(cell, f, old, title, shift), leads = a => ['new', 'form'].includes(a.lead) && a[a.lead] !== null && a[a.lead] !== undefined
  if (typeof first === 'string' || !leads(first)) return first
  const seen = [first[first.lead]], none = text => ({ ...first, lead: 'keep', form: first.lead === 'form' ? text : first.form })
  while (seen.length < 5) {
    const text = seen.at(-1), then = text === old ? text : decideOnce(['s', text, cell[0] === 's' ? cell[2] : ''], f, old, title, shift)
    if (typeof then !== 'string' && !leads(then)) return none(then.ask === 'word' && then.form || text)
    const next = typeof then === 'string' ? then : then[then.lead]
    if (next === text) return first.lead === 'form' ? { ...first, form: text } : text === first.new ? first : none()
    seen.push(next)
  }
  return { ...first, lead: 'keep' }
}
function decideOnce([kind, value, look = '', places = null, formula = null], f, old, title, shift) {  // 9.2 and 9.4 -> a text, or {ask, ...}
  const ask = (ask, write, form = null, lead = 'keep') => ({ ask, new: write, form, lead }), number = f.number && !title
  if (kind === 'n') value = Number(value)
  const asText = kind === 's' && number && asNumber(value)
  if (asText) { value = asText[0]; look = ''; places = null } else if (kind === 's') return decideText(value, f, old, title, look === 'mark')
  if (kind === 'e') return ask(value === null ? 'no-result' : 'error', null)
  if (kind === 'b') return f.trueWords && !title ? f.trueWords[value ? 0 : 1] : ask('truth', value ? 'TRUE' : 'FALSE')
  if (kind !== 'd' && (Math.abs(value) >= 1e15 || value && Math.abs(value) < 1e-15)) return ask('long', null)
  const whole = Number.isInteger(value), own = f.number || f.isNew, inColumn = v => numberText(v, own && !title ? Number.isInteger(v) ? f.whole : f.decimals : places ?? 0)
  if (look === 'date') {                                             // line 2
    const m = kind === 'd' && /^(\d{4}-\d\d-\d\d)(?:T(\d\d:\d\d)(?::00(?:\.0+)?)?Z?)?$/.exec(value)
    const text = kind === 'd' ? m && m[1] + ((m[2] ?? '00:00') === '00:00' ? '' : ' ' + m[2]) : value >= 0 ? dayText(value + (value >= 1 ? shift : 0)) : null
    const year = text && f.date === 'iso' && isoDay.exec(text)?.[1]
    if (year && !title && year >= f.years[0] - 10 && year <= f.years[1] + 10) return text
    const plain = kind === 'd' || f.date || isDay(Math.trunc(value + shift)) ? null : number ? inColumn(value) : numberText(value, 0)
    return ask('date', plain, f.inForm(text), plain && number && Math.abs(value) >= 1 ? 'new' : 'keep')
  }
  const plain = numberText(value, 0), padded = asText || kind === 'n' ? inColumn(value) : plain, twin = t => numbersIn(t).has(fifteen(value).join())
  if (look === 'percent') return ask('percent', plain, numberText(Number(`${plain}e2`), 0) + '%')
  if (title) return look ? ask('form', plain) : old && old !== plain && twin(old) ? ask('twin', plain) : isDay(value + shift) ? ask('maybe-date', plain, dayText(value + shift)) : plain
  if (!f.number && plain === old) return old
  if (!f.number && old && twin(old)) return ask('twin', plain)
  if (asText && asNumber(old ?? '')?.[0] === value) return padded === old ? old : ask('twin', padded)
  if (look === 'pad') return ask('form', plain, whole && value >= 0 ? plain.padStart(places, '0') : null, 'form')
  if (look === 'other') return ask('form', padded)
  const before = asNumber(old ?? '')?.[0], near = before !== undefined && Math.abs(value) <= 3 * Math.abs(before) && Math.abs(before) <= 3 * Math.abs(value)
  if (isDay(value + shift) && !f.holdsDays && !near) return ask('maybe-date', padded, f.inForm(dayText(value + shift)))
  if (f.mark) return ask('apostrophe', padded, "'" + plain, 'form')
  if (whole && value > 0 && f.plus) return ask('plus', plain, '+' + plain, f.plus === 'all' ? 'form' : 'none')
  if (whole && value >= 0 && plain.length < f.length) return ask('zeros', plain, plain.padStart(f.length, '0'), f.zeros ? 'form' : 'new')
  const digits = fifteen(value)[1].length, fraction = (plain.split('.')[1] ?? '').length
  const short = (v, d) => (formula !== null || digits === 15) && fraction > d ? rounded(v, d) : numberText(v, d)
  if (f.comma !== null) return ask('comma', plain, short(value, f.comma).replace('.', ','), 'form')
  if (value < 0 && f.brackets) return ask('word', plain, `(${short(-value, places ?? 0)})`, 'form')
  if (f.grouped !== null && Math.abs(value) >= 1000) return ask('comma', plain, short(value, f.grouped).replace(/^(-?)([0-9]+)/, (_, s, w) => s + w.replace(/\B(?=([0-9]{3})+$)/g, ',')), 'form')
  if (f.spelling) return ask('spelling', plain, numberText(value, f.mostPlaces))
  if (f.noDay(plain) || !f.plain || !f.number && (!whole && !f.point || value < 0 && !f.minus)) return ask('word', padded)
  const most = own ? f.mostPlaces : places ?? 15
  if (fraction > most || !whole && digits === 15) {                  // line 17
    const to = own ? most : places, less = to === null ? null : rounded(value, to)
    return ask('decimals', padded, less && own && !f.decimals ? numberText(+less, 0) : less, formula === null ? 'new' : own && to ? 'form' : 'keep')
  }
  if (f.number && f.mostPlaces && whole && f.biggest && Math.abs(value) > 10 * f.biggest) return ask('far', padded)
  return padded
}
function decideText(text, f, old, title, mark) {                     // 9.3
  const ask = (ask, form = null, lead = 'keep') => ({ ask, new: text, form, lead }), clean = visible(text)
  const inColumn = t => { const n = f.number && !title && asNumber(t.replace(/\p{White_Space}/gu, '')); return n ? numberText(n[0], Math.max(n[1], Number.isInteger(n[0]) ? f.whole : f.decimals)) : t }
  if (clean !== text && !f.hidden && !hiddenIn(old ?? '')) return ask('hidden', inColumn(clean), 'form')
  if (!title && f.western && eastern.test(text) && !/\p{L}/u.test(text)) return ask('digits', inColumn(toWestern(clean)), 'form')
  if (text[0] !== "'" && (old?.[0] === "'" || !title && (f.mark || mark && f.someMark))) return ask('apostrophe', "'" + text, 'form')
  if (title || f.number && (f.words.has(text) || /^-0(\.0+)?$/.test(text))) return text
  if (f.number) { const point = /^-?[0-9]+,([0-9]{1,2}|[0-9]{4,})$/.test(clean) ? clean.replace(',', '.') : clean, n = inColumn(point); return ask('word', n === clean ? null : n) }
  if (f.comma !== null && /^-?[0-9]+\.[0-9]+$/.test(text) && !f.words.has(text)) return ask('comma', text.replace('.', ','), 'form')
  if (f.noDay(text)) return ask('word', f.tidy(text))
  return text[0] === '=' && text.length > 1 && !f.equals ? ask('equals') : text
}
function optionsOf(a, old, sure) {                                   // 9.6 -> [[answer, text], ...], and is the first one suggested?
  const texts = { keep: old !== null && (sure || a.ask === 'twin') ? old : null, new: a.new, form: a.form }, out = []
  for (const answer of [a.lead, 'keep', 'new', 'form']) {
    const text = texts[answer]
    if (text !== null && text !== undefined && !out.some(o => o[1] === text) && (answer === 'keep' || text !== texts.keep)) out.push([answer, text])
  }
  let lead = out.length > 0 && ['keep', a.lead].includes(out[0][0])
  if (texts.keep === null && !out.some(o => o[1] === '')) { out.push(['empty', '']); lead ||= old === null && out.length === 1 }
  return [out, lead]
}

// ---------------------------------------------------------------- chapter 6: reading the workbook

const broken = detail => new Refused('broken', { detail }), tooLarge = detail => new Refused('too-large', { detail })
const usual = { parts: 10000, unpacked: 2 ** 31, string: 1048576, cells: 30000000 }
function unzip(data, limits = usual) {                        // -> Map: name in small letters -> bytes
  if (inside(data, 0xd0, 0xcf, 0x11, 0xe0, 0xa1, 0xb1, 0x1a, 0xe1)) throw new Refused('not-xlsx')
  let end = data.length - 22
  while (end >= 0 && !(data.readUInt32LE(end) === 0x06054b50 && end + 22 + data.readUInt16LE(end + 20) === data.length)) end--
  if (end < 0) throw new Refused('not-complete')
  const count = data.readUInt16LE(end + 10), parts = new Map()
  if (count > limits.parts) throw tooLarge('parts')
  let at = data.readUInt32LE(end + 16), left = limits.unpacked
  for (let n = 0; n < count; n++) {
    if (at + 46 > end || data.readUInt32LE(at) !== 0x02014b50) throw broken('the list of parts')
    const flags = data.readUInt16LE(at + 8), method = data.readUInt16LE(at + 10), sum = data.readUInt32LE(at + 16), packed = data.readUInt32LE(at + 20)
    const size = data.readUInt32LE(at + 24), [long, extra, note] = [28, 30, 32].map(o => data.readUInt16LE(at + o)), from = data.readUInt32LE(at + 42)
    const raw = data.subarray(at + 46, at + 46 + long), name = raw.toString('utf8').toLowerCase()
    at += 46 + long + extra + note
    if (flags & 1) throw new Refused('not-xlsx')
    if (parts.has(name) || method !== 0 && method !== 8 || from + 30 > data.length || data.readUInt32LE(from) !== 0x04034b50 || !raw.equals(data.subarray(from + 30, from + 30 + data.readUInt16LE(from + 26)))) throw broken(name)
    const start = from + 30 + data.readUInt16LE(from + 26) + data.readUInt16LE(from + 28)
    let bytes = data.subarray(start, start + packed)
    if (method === 8) try { bytes = inflateRawSync(bytes, { maxOutputLength: Math.max(1, left) }) } catch (e) { throw e.code === 'ERR_BUFFER_TOO_LARGE' ? tooLarge(name) : broken(name) }
    if ((left -= bytes.length) < 0) throw tooLarge(name)
    if (bytes.length !== size || crc32(bytes) !== sum) throw broken(name)
    parts.set(name, bytes)
  }
  return parts
}

const lineFeeds = t => t.replace(/\r\n?/g, '\n'), names = { lt: '<', gt: '>', amp: '&', quot: '"', apos: "'" }
function plainXml(text) {
  if (/[\0-\x08\x0b\x0c\x0e-\x1f\ufffe\uffff]|&(?!(lt|gt|amp|quot|apos|#[0-9]+|#x[0-9A-Fa-f]+);)/.test(text)) throw broken('a sign that XML does not allow')
  return text.includes('&') ? text.replace(/&(?:#x([0-9A-Fa-f]+)|#([0-9]+)|([a-z]+));/g, (all, hex, number, name) => {
    const n = name ? 32 : parseInt(hex ?? number, hex ? 16 : 10)
    if (!(n === 9 || n === 10 || n === 13 || n > 31 && n < 0xd800 || n > 0xdfff && n < 0xfffe || n > 0xffff && n < 0x110000)) throw broken(all)
    return name ? names[name] : String.fromCodePoint(n)
  }) : text
}
function readXml(bytes) {                                     // -> the first element: { tag, space, attrs, kids, text }
  let text = isUtf8(bytes)
  if (text === null) throw broken('no UTF-8')
  text = lineFeeds(text.replace(/^\ufeff/, '')).replace(/^<\?xml[ \t\n]+version[ \t\n]*=[ \t\n]*(["'])[\w.:-]*\1([ \t\n]+encoding[ \t\n]*=[ \t\n]*(["'])utf-8\3)?([ \t\n]+standalone[ \t\n]*=[ \t\n]*(["'])(yes|no)\5)?[ \t\n]*\?>/i, '')
  if (/<[!?]/.test(text)) throw broken('a comment, a DOCTYPE or CDATA')
  const top = { kids: [], text: '', spaces: { xml: 'xml' } }, open = [top]
  const part = '[\\p{L}_][\\p{L}\\p{M}\\p{N}_.-]*', name = `${part}(?::${part})?`
  const token = new RegExp(`([^<]*)(?:<(/?)(${name})((?:[ \\t\\n]+${name}[ \\t\\n]*=[ \\t\\n]*(?:"[^"<]*"|'[^'<]*'))*)[ \\t\\n]*(/?)>|$)`, 'gyu')
  while (token.lastIndex < text.length) {
    const found = token.exec(text)
    if (!found) throw broken('XML')
    const [, words, close, name, inner, empty] = found, here = open.at(-1)
    if (words.includes(']]>')) throw broken(']]>')
    if (words) here.text += plainXml(words)
    if (!name) break
    if (close) { if (here.name !== name || inner || empty || open.length < 2) throw broken('</' + name); open.pop(); continue }
    const attrs = {}
    for (const [, a, value] of inner.matchAll(/([^ \t\n='"]+)[ \t\n]*=[ \t\n]*("[^"]*"|'[^']*')/g)) { if (a in attrs) throw broken('twice: ' + a); attrs[a] = plainXml(value.slice(1, -1).replace(/[\t\n]/g, ' ')) }
    const spaces = Object.keys(attrs).some(a => a.startsWith('xmlns')) ? { ...here.spaces, ...Object.fromEntries(Object.entries(attrs).filter(([a]) => /^xmlns(:|$)/.test(a)).map(([a, v]) => [a.slice(6), v])) } : here.spaces
    const [prefix, tag] = name.includes(':') ? name.split(':') : ['', name]
    for (const n of [name, ...Object.keys(attrs)]) { const [p, tail, more] = n.split(':'); if (more !== undefined || tail === '' || tail && (p === 'xmlns' ? !attrs[n] : !spaces[p])) throw broken('prefix ' + n) }
    const ours = open.length < 2 || spaces[prefix] === open[1].space                 // an element of another namespace is none of ours
    const element = { name, tag: ours ? tag : `{${spaces[prefix]}}${tag}`, space: spaces[prefix], attrs, kids: [], text: '', spaces }
    here.kids.push(element)
    if (!empty) open.push(element)
  }
  if (open.length > 1 || top.kids.length !== 1 || /[^ \t\n]/.test(top.text)) throw broken('XML')
  return top.kids[0]
}

const spreadsheet = ['http://schemas.openxmlformats.org/spreadsheetml/2006/main', 'http://purl.oclc.org/ooxml/spreadsheetml/main']
const columnOf = letters => [...letters].reduce((n, l) => n * 26 + l.charCodeAt(0) - 64, 0)
const lettersOf = n => n ? lettersOf(Math.floor((n - 1) / 26)) + String.fromCharCode(65 + (n - 1) % 26) : ''
const placeOf = text => { const m = /^([A-Z]{1,3})([1-9][0-9]{0,6})$/.exec(text ?? ''); return m && [+m[2], columnOf(m[1])] }      // C2 -> [2, 3]
function plainText(text) {                                    // _x000D_ -> the character
  return text.replace(/_x([0-9A-Fa-f]{4})_/g, (_, hex) => String.fromCharCode(parseInt(hex, 16))).toWellFormed()
}
function lookOf(form) {                                       // -> [look, places]
  form = form.split(';')[0].replace(/\[\$[^\]]*\]|\[(black|blue|cyan|green|magenta|red|white|yellow|color ?[0-9]+)\]|_.|\*./gi, '')
  const words = [...form.matchAll(/"([^"]*)"|\\(.)/g)].map(m => m[1] ?? m[2]).join(''), money = /[-+() $\u00a3\u00a5\u20ac\u20c0\u20c1\ufdfc]/g
  form = form.replace(/"[^"]*"|\\./g, '')
  if (/general/i.test(form)) return /^\s*general\s*$/i.test(form) && !words ? ['', null] : ['other', null]
  if (/[<>=]/.test(form)) return ['other', null]
  if (/[dmyhsb]|\[/i.test(form)) return ['date', null]
  if (form.includes('%')) return ['percent', null]
  if (form.trim() === '@' && !words) return ['', null]
  form = form.replace(money, '')
  if (words.replace(money, '')) return ['other', null]
  if (/^0{2,}$/.test(form)) return ['pad', form.length]
  const m = /^(?:#,##0|#,###|#,#|0|#+0?)(?:\.([0#]+))?$/.exec(form)
  return m ? ['', (m[1] ?? '').length] : ['other', null]
}
function childrenOf(e, ...names) {                                // the children of an element that holds values: nothing else may stand there
  if (/[^ \t\r\n]/.test(e.text)) throw broken('a stray text in ' + e.tag)
  for (const k of e.kids) if (!names.includes(k.tag)) throw broken(k.tag + ' in ' + e.tag)
  return e.kids
}
class Workbook {
  constructor(parts, builtIn, limits = usual) {
    Object.assign(this, { parts, limits, sheets: [], tabs: [], names: [], shift: 0, byHand: false })
    if (!parts.has('[content_types].xml') || !parts.has('xl/workbook.xml')) throw new Refused('not-xlsx')
    const targets = {}
    for (const r of readXml(parts.get('xl/_rels/workbook.xml.rels') ?? Buffer.alloc(0)).kids) {
      const { Id, Type = '', Target = '', TargetMode } = r.attrs
      if (TargetMode !== 'External') targets[Id] = [Type.split('/').at(-1), Target[0] === '/' ? Target.slice(1) : new URL('xl/' + Target, 'x://x/').pathname.slice(1)]
    }
    for (const e of this.xml('xl/workbook.xml').kids) {
      if (e.tag === 'workbookPr' && ['1', 'true'].includes(e.attrs.date1904)) this.shift = 1462
      if (e.tag === 'calcPr') this.byHand = (e.attrs.calcMode ?? 'auto') !== 'auto' || ['0', 'false'].includes(e.attrs.calcCompleted)
      if (e.tag === 'sheets') for (const s of e.kids.filter(k => k.tag === 'sheet')) {
        const [kind, part] = targets[Object.entries(s.attrs).find(([a]) => a.endsWith(':id'))?.[1]] ?? []
        if (kind === 'worksheet') { if (!s.attrs.name) throw broken('a sheet without a name'); this.sheets.push([s.attrs.name, part]) }
        this.tabs.push(kind === 'worksheet' ? this.sheets.at(-1) : null)
      }
      const named = e.tag === 'definedNames' ? e.kids.filter(k => k.tag === 'definedName') : []
      if (named.some(n => n.kids.length)) throw broken('an element in a name')
      if (e.tag === 'definedNames') this.names = named.map(n => ({ name: n.attrs.name, own: 'localSheetId' in n.attrs, copy: n.attrs.localSheetId, text: n.text }))
    }
    for (const kind of ['sharedStrings', 'styles']) if (Object.values(targets).filter(t => t[0] === kind).length > 1) throw broken('two parts of one kind')
    const other = Object.fromEntries(Object.values(targets).filter(t => parts.has(t[1].toLowerCase()))), kids = (part, tag) => part ? this.xml(part).kids.filter(e => e.tag === tag) : []
    this.strings = other.sharedStrings ? childrenOf(this.xml(other.sharedStrings), 'si', 'extLst').filter(e => e.tag === 'si').map(si => this.words(si)) : []
    const forms = Object.fromEntries(kids(other.styles, 'numFmts').flatMap(e => e.kids).filter(f => f.tag === 'numFmt').map(f => [f.attrs.numFmtId, f.attrs.formatCode ?? '']))
    this.looks = kids(other.styles, 'cellXfs').flatMap(e => childrenOf(e, 'xf')).map(xf => {
      const n = xf.attrs.numFmtId ?? '0'
      return [...n in forms ? lookOf(forms[n]) : builtIn[n] ?? ['other', null], ['1', 'true'].includes(xf.attrs.quotePrefix)]
    })
    if (!this.looks.length) this.looks = [['', null, false]]
  }
  xml(part) {
    const bytes = this.parts.get(part?.toLowerCase())
    if (!bytes) throw broken('no part ' + part)
    const root = readXml(bytes)
    if (!spreadsheet.includes(root.space)) throw broken('no spreadsheet')
    return root
  }
  words(si) {                                                        // the text of <si> or <is>
    const parts = childrenOf(si, 't', 'r', 'rPh', 'phoneticPr'), whole = parts.filter(e => e.tag === 't'), runs = parts.filter(e => e.tag === 'r').map(r => childrenOf(r, 't', 'rPr').filter(t => t.tag === 't'))
    const all = [...runs, whole]
    if (whole.length + (runs.length > 0) > 1 || all.some(run => run.length > 1 || run.some(t => t.kids.length))) throw broken('a text with two forms')
    return all.flat().map(t => { if (t.text.length > this.limits.string) throw tooLarge('a text'); return plainText(t.text) }).join('')
  }
  sheet(part) {                                                      // rows: Map: row -> Map: column -> cell. Everything from 1
    const out = { rows: new Map(), merged: [], hidden: new Set(), hiddenColumns: new Set(), table: false, spilled: new Map() }, wide = []
    let y = 0, count = 0, seen = 0
    for (const e of this.xml(part).kids) {
      if (e.tag === 'sheetData') {
        if (seen++) throw broken('two sheetData')
        for (const row of childrenOf(e, 'row')) {
          const r = row.attrs.r, here = r === undefined ? y + 1 : /^[1-9][0-9]{0,6}$/.test(r) ? +r : 0
          if (here <= y || here > 1048576) throw broken('row ' + r)
          y = here
          if (['1', 'true'].includes(row.attrs.hidden)) out.hidden.add(y)
          const cells = new Map()
          let x = 0
          for (const c of childrenOf(row, 'c', 'extLst')) {
            if (c.tag === 'extLst') continue
            const place = c.attrs.r === undefined ? [y, x + 1] : placeOf(c.attrs.r)
            if (!place || place[0] !== y || place[1] <= x || place[1] > 16384) throw broken('cell ' + c.attrs.r)
            x = place[1]
            const cell = this.cell(c)
            if (cell) { cells.set(x, cell); if (++count > this.limits.cells) throw tooLarge('cells') }
            const f = c.kids.find(k => k.tag === 'f')
            if (f && ['array', 'dataTable'].includes(f.attrs.t) && f.attrs.ref && f.attrs.ref !== c.attrs.r) wide.push([f.attrs.ref, f.text])
          }
          if (cells.size) out.rows.set(y, cells)
        }
      }
      if (e.tag === 'cols') for (const col of e.kids) if (col.tag === 'col' && ['1', 'true'].includes(col.attrs.hidden)) for (let x = +col.attrs.min; x <= +col.attrs.max; x++) out.hiddenColumns.add(x)
      if (e.tag === 'mergeCells') for (const m of e.kids.filter(k => k.tag === 'mergeCell')) { const ends = (m.attrs.ref ?? '').split(':').map(placeOf); if (ends.length === 2 && ends.every(Boolean)) out.merged.push(ends) }
      if (e.tag === 'tableParts') out.table = e.kids.some(k => k.tag === 'tablePart')
    }
    for (const [ref, formula] of wide) {
      const ends = ref.split(':').map(placeOf)
      if (ends.length !== 2 || !ends.every(Boolean)) throw broken('a formula for ' + ref)
      for (const [row, cells] of out.rows) if (row >= ends[0][0] && row <= ends[1][0]) for (const [x, cell] of cells) if (x >= ends[0][1] && x <= ends[1][1] && cell[4] === null) { cell[4] = formula; out.spilled.set(`${row} ${x}`, ends[0][0]) }
    }
    return out
  }
  cell(c) {                                                          // -> [kind, value, look, places, formula], or null: empty
    const has = {}, bad = broken('cell ' + c.attrs.r)
    for (const k of childrenOf(c, 'f', 'v', 'is', 'extLst')) { if (k.tag in has || k.tag.length === 1 && k.kids.length) throw bad; has[k.tag] = k }
    const kind = c.attrs.t ?? 'n', formula = has.f ? has.f.text : null, look = this.looks[c.attrs.s ?? 0], text = t => t ? ['s', t, look?.[2] ? 'mark' : '', null, formula] : null
    if (kind === 'inlineStr') return text(has.is ? this.words(has.is) : '')
    let value = has.v?.text
    if (!value && kind !== 'str' || value === undefined) return formula === null ? null : ['e', null, '', null, formula]
    if (kind === 'str') return value ? ['s', plainText(value), '', null, formula] : null
    if (kind === 's') { if (!/^[0-9]{1,9}$/.test(value) || +value >= this.strings.length) throw bad; return text(this.strings[+value]) }
    value = value.replace(/^[ \t\r\n]+|[ \t\r\n]+$/g, '')
    if (kind === 'b' && /^(0|1|true|false)$/.test(value)) return ['b', value === '1' || value === 'true', '', null, formula]
    if (kind === 'e' && /^#[A-Z0-9/_!?]+$/.test(value)) return ['e', value, '', null, formula]
    if (kind === 'd' && /^[0-9T:.Z+-]{4,40}$/.test(value)) return ['d', value, 'date', null, formula]
    if (kind !== 'n' || !/^[+-]?([0-9]+(\.[0-9]*)?|\.[0-9]+)(E[+-]?[0-9]+)?$/i.test(value) || !Number.isFinite(+value) || !look) throw bad
    return ['n', +value + 0, look[0], look[1], formula]
  }
}

// ---------------------------------------------------------------- chapter 7: which column is which

const valueOf = cell => !cell ? null : cell[0] === 'n' || cell[0] === 's' ? cell[1] : [cell[0], cell[1]]      // compared as JSON
function findPlaces(book, table, sha, allowed = ['added']) {   // -> { part, now }: now[old column from 0] = its column from 1, or null
  const marks = book.names.filter(n => !n.own).map(n => [/^_nm_(?:([0-9a-f]{8})_)?c([0-9]{5})$/i.exec(n.name), /^(?:'((?:[^']|'')+)'|([^'!#]+))!\$([A-Z]{1,3})(?:\$1)?:\$\3(?:\$1048576)?$/.exec(n.text), n.text.includes('#REF!')]).filter(m => m[0])
  if (marks.some(([m]) => m[1] && m[1].toLowerCase() !== sha.slice(0, 8))) throw new Refused('other-file')
  if (!marks.length) {
    const titles = table.titles ? table.put[table.head] : [], fits = !titles.length || titles.length < table.width || titles.some(t => t === null) || new Set(titles.map(t => JSON.stringify(t))).size < titles.length ? [] : book.sheets.filter(([, part]) => {
      const row = book.sheet(part).rows.get(table.head + 1)
      return row && titles.every((t, c) => JSON.stringify(valueOf(row.get(c + 1))) === JSON.stringify(t))
    })
    if (fits.length !== 1) throw new Refused('sheet-unknown')
    return { part: fits[0][1], now: titles.map((_, c) => c + 1) }
  }
  const now = Array.from({ length: table.width }, () => undefined), sheets = new Set()
  for (const [m, at, gone] of marks) {
    const c = +m[2] - 1
    if (!(c in now) || now[c] !== undefined || !at && !gone) throw new Refused('marks-broken')
    now[c] = at ? columnOf(at[3]) : null
    if (at) sheets.add((at[1] ?? at[2]).replaceAll("''", "'"))
  }
  const there = now.filter(x => x)
  if (now.includes(undefined) || sheets.size > 1 || new Set(there).size < there.length) throw new Refused('marks-broken')
  if (!there.length) throw new Refused('sheet-gone')
  const sheet = book.sheets.find(s => s[0].toLowerCase() === [...sheets][0].toLowerCase())
  if (!sheet) throw new Refused('sheet-gone')
  if (there.length < now.length && !allowed.includes('deleted')) throw new Refused('column-deleted')
  if (there.some((x, i) => i && x < there[i - 1]) && !allowed.includes('moved')) throw new Refused('column-moved')
  return { part: sheet[1], now }
}

// ---------------------------------------------------------------- chapters 9.5 and 10: the whole sheet

const order = 'head alone column error no-result stale long twin zeros plus apostrophe date maybe-date percent truth form decimals comma spelling digits far word hidden equals letters merged titles shifted-row emptied-row blank-row total-row loose-row'.split(' ')
const equal = (a, b) => JSON.stringify(a) === JSON.stringify(b), count = list => { const m = new Map(); for (const x of list) m.set(x, (m.get(x) ?? 0) + 1); return m }
const newColumn = cells => {                                         // chapter 7: a column that the CSV does not have
  const shown = cells.filter(c => c[0] === 'n' && !c[2] && c[3] !== null).map(c => c[3]), usual = shown.length ? often(shown) : 0
  return Object.assign(new Facts(new Table('n,title\r\nx,\r\n'), 1), { isNew: true, holdsDays: true, whole: usual, decimals: usual, mostPlaces: shown.length ? Math.max(...shown) : 2 })
}
function shown([kind, value, look], shift) {                         // what the person sees
  if (kind === 'b') return value ? 'TRUE' : 'FALSE'
  if (kind !== 'n') return value ?? ''
  if (look === 'percent' && Math.abs(value) < 1e15) return numberText(Number(numberText(value, 0) + 'e2'), 0) + '%'
  return look === 'date' && value >= 0 && dayText(value + (value >= 1 ? shift : 0)) || numberText(value, 0)
}
function longestRise(list) {                                          // -> the places of its longest rising part. Of several the one with the smallest last number, and so on upwards
  const ends = [], before = []                                       // ends[i]: where the smallest end of a part with i + 1 numbers stands
  list.forEach((x, n) => { let i = ends.findIndex(e => list[e] >= x); if (i < 0) i = ends.length; before[n] = ends[i - 1]; ends[i] = n })
  const out = []
  for (let n = ends.at(-1); n !== undefined; n = before[n]) out.unshift(n)
  return out
}
class Review {
  constructor(book, table, { letters = 'utf-8', mark = '', sha, allowed, places }) {
    Object.assign(this, { table, letters, mark, facts: table.forms.map((_, c) => new Facts(table, c)), warnings: [], notes: [], shift: book.shift })
    const { part, now } = places ?? findPlaces(book, table, sha, allowed), sheet = this.sheet = book.sheet(part), at = new Map(now.map((x, c) => [x, c]).filter(([x]) => x))
    this.now = now
    // how this file writes
    const ends = table.rows.map(r => r.end).filter(Boolean), breaks = table.text.flat().filter(t => t.includes('\n')), all = this.facts.map(f => f.quoted).filter(q => q !== null)
    this.end = ends.length ? mostCommon(ends, higher) : '\r\n'
    this.inner = breaks.filter(t => t.includes('\r\n')).length * 2 > breaks.length ? '\r\n' : '\n'
    this.quoted = all.filter(q => q).length * 2 > all.length
    const widths = table.rows.slice(table.head + 1).map(r => r.fields).filter(f => f.length > 1 || f[0]).map(f => f.length)
    this.width = widths.length ? mostCommon(widths, higher) : table.width
    // the rows of the sheet, only the columns of the CSV. What is empty at the end does not count, on both sides
    const rows = this.found = Array.from({ length: Math.max(0, ...sheet.rows.keys()) }, (_, y) => new Map([...sheet.rows.get(y + 1) ?? []].filter(([x]) => at.has(x)).map(([x, cell]) => [at.get(x), cell])))
    while (rows.length && !rows.at(-1).size) rows.pop()
    let old = table.put.length
    while (old && table.put[old - 1].every(v => v === null)) old--
    this.old = old
    if (old && !rows.length) throw new Refused('sheet-empty')
    const alive = now.map((x, c) => x ? c : -1).filter(c => c >= 0), likely = this.likely()
    this.name = alive[nameColumn(table.put.slice(table.head + 1, old).map(r => alive.map(c => r[c] ?? null)))] ?? -1
    const pair = matchRows(table.put.slice(0, old).map(r => alive.map(c => r[c] ?? null)), rows.map(r => alive.map(c => likely(c, valueOf(r.get(c))))), table.head)
    const aside = this.shifted(pair, alive)
    const least = table.put.slice(table.head + 1, old).map(r => alive.filter(c => r[c] != null).length).reduce((a, n) => n && n < a ? n : a, Infinity)
    const last = pair.findLastIndex(p => p), head = table.titles ? pair.findIndex(p => p?.[0] === table.head) : -1
    const area = (y, c) => sheet.merged.some(([a, b]) => y + 1 >= a[0] && y + 1 <= b[0] && now[c] >= a[1] && now[c] <= b[1] && !(y + 1 === a[0] && now[c] === a[1]))
    let gap = false
    this.rows = []
    const strange = new Map()                                        // columns that the CSV does not have: column -> [row, cell]
    for (const [y, r] of sheet.rows) for (const [x, cell] of r) if (!at.has(x)) strange.set(x, [...strange.get(x) ?? [], [y - 1, cell]])
    const beside = new Set([...strange.values()].flat().map(([y]) => y)), below = [...beside].filter(y => y >= rows.length).sort((a, b) => a - b)
    for (const [cells, y] of [...rows.map((r, y) => [r, y]), ...below.map(y => [new Map(), y])]) {
      const [source, sure] = pair[y] ?? [null, false], row = { y, source, sure, kind: null, cells: [], more: new Map(), count: 1 }, isOld = source !== null
      const wide = [...cells].some(([c, cell]) => overMany(cell) && !pair[(sheet.spilled.get(`${y + 1} ${now[c]}`) ?? y + 1) - 1])
      if (!isOld && !cells.size) {
        row.kind = 'blank-row'; gap ||= y > last
        const before = this.rows.at(-1)
        if (before?.kind === 'blank-row' && !beside.has(y) && !beside.has(before.y)) { before.count++; continue }
      } else if (isOld && !cells.size && table.put[source].some((v, c) => v !== null && now[c])) row.kind = 'emptied-row'
      else if (aside.has(y)) row.kind = 'shifted-row'
      else if (!isOld && wide) row.kind = 'total-row'
      else if (!isOld && (gap || y < head || head >= 0 && alive.every(c => equal(table.put[table.head][c] ?? null, valueOf(cells.get(c)))) || least < Infinity && cells.size < 3 && cells.size * 3 <= least)) row.kind = 'loose-row'
      const raw = isOld ? table.rows[source].fields : [], title = table.titles && source === table.head
      for (let c = 0; c < Math.max(raw.length, isOld ? 0 : this.width, ...[...cells.keys()].map(k => k + 1)); c++) {
        const cell = cells.get(c), here = c < raw.length, was = here ? table.text[source][c] : isOld ? '' : null
        if (!now[c]) { row.cells.push(null); continue }
        if (equal(here ? table.put[source][c] : null, valueOf(cell))) { row.cells.push(here ? raw[c] : this.field('', c)); continue }
        const slot = this.slot(cell, this.facts[c], was, title)
        if (!slot.ask && here && lineFeeds(slot.text) === lineFeeds(was)) { row.cells.push(raw[c]); continue }
        if (!slot.ask) {
          if (!cell && area(y, c)) question(slot, 'merged')
          else if (title && sheet.table) question(slot, 'titles')
        }
        if (book.byHand) oldResult(slot)
        row.cells.push(slot)
      }
      this.rows.push(row)
    }
    this.alone()
    const first = this.rows.find(r => r.source !== null && table.text[r.source].some(t => t))?.source
    this.head = !table.titles || !old || first === table.head ? 'fine' : head >= 0 ? 'moved' : 'gone'
    // columns that the CSV does not have
    this.extra = new Map()
    const wide = Math.max(...at.keys()), titleRow = this.rows.find(r => table.titles && r.source === table.head)?.y
    for (const [x, cells] of [...strange].sort((a, b) => a[0] - b[0])) {
      let touches = true
      for (let k = wide + 1; k < x; k++) touches &&= strange.has(k)
      this.extra.set(x, { title: cells.filter(([y]) => y === titleRow).map(([, c]) => shown(c, book.shift))[0] ?? '', count: cells.length, can: touches && cells.some(([y]) => rows[y]?.size) })
      const facts = newColumn(cells.filter(([y]) => y !== titleRow).map(([, c]) => c))
      for (const [y, cell] of cells) {
        const slot = this.slot(cell, facts, null, y === titleRow)
        if (book.byHand) oldResult(slot)
        this.rows.find(r => r.y === y)?.more.set(x, slot)
      }
    }
    const formulas = rows.flatMap(r => [...r.values()]).filter(c => c[4] !== null).length, hidden = [...sheet.hidden].filter(y => y <= rows.length).length
    if (formulas) this.notes.push(['formulas', formulas])
    if (hidden) this.notes.push(['hidden-rows', hidden])
    if (book.sheets.length > 1) this.notes.push(['other-sheets', book.sheets.length - 1])
    const values = s => JSON.stringify([...s.rows].map(([y, r]) => [y, [...r].map(([x, c]) => [x, valueOf(c)])]))
    for (const n of new Set(book.names.filter(n => n.own && /^_nm_/.test(n.name)).map(n => +n.copy))) if (book.tabs[n] && book.tabs[n][1] !== part && values(book.sheet(book.tabs[n][1])) !== values(sheet)) this.warnings.push(['copy-differs', book.tabs[n][0]])
  }
  likely() {                                                         // chapter 8: whole columns made to numbers or to texts are still the same rows
    const seen = this.table.forms.map(() => null)
    return (c, v) => {
      if (this.table.forms[c].number) return typeof v === 'string' && asNumber(v) ? asNumber(v)[0] : v
      if (typeof v !== 'number') return v
      if (!seen[c]) { seen[c] = new Map(); for (const t of new Set(this.table.put.slice(this.table.head + 1).map(r => r[c]).filter(t => t))) for (const n of numbersIn(t)) seen[c].set(n, [...seen[c].get(n) ?? [], t]) }
      const texts = seen[c].get(fifteen(v).join())
      return texts?.length === 1 ? texts[0] : v
    }
  }
  slot(cell, facts, was, title) {                                    // -> { text, ask, old, now, formula }
    if (!cell) return { text: '', ask: null, old: was, now: '', formula: false }
    const got = decide(cell, facts, was, title, this.shift), slot = { text: typeof got === 'string' ? got : null, ask: typeof got === 'string' ? null : got, old: was, now: shown(cell, this.shift), formula: cell[4] !== null }
    if (!slot.ask && !this.fits(slot.text)) {
      const alike = slot.text.replaceAll('\u06cc', '\u064a').replaceAll('\u06a9', '\u0643')
      Object.assign(slot, { ask: { ask: 'letters', new: null, form: this.fits(alike) ? alike : null, lead: 'keep' }, text: null })
    } else if (slot.ask) for (const k of ['new', 'form']) if (slot.ask[k] && !this.fits(slot.ask[k])) slot.ask = { ...slot.ask, [k]: null }
    return slot
  }
  fits(text) { return !text.includes('\0') && (!(this.letters in tables) || [...text].every(l => tables[this.letters].includes(l))) }
  field(text, c, old = null) {                                       // 10.4: a text as a field
    const f = c === null ? null : this.facts[c]
    text = text.replaceAll('\r\n', '\n').replaceAll('\n', old?.includes('\n') ? old.includes('\r\n') ? '\r\n' : '\n' : this.inner)
    const quoted = text === '' ? f?.emptyQuoted ?? (this.quoted && (f?.quoted ?? this.quoted)) : f?.quoted ?? this.quoted
    return quoted || this.table.special.test(text) ? `"${text.replaceAll('"', '""')}"` : text
  }
  shifted(pair, alive) {                                             // 9.5: a cell of a row was deleted or inserted, and those behind it moved
    const { put, head } = this.table, found = new Set(), taken = new Set(pair.filter(p => p).map(p => p[0]))
    let above = -1
    this.found.forEach((cells, y) => {
      if (pair[y]) above = pair[y][0]
      if (!cells.size || pair[y] && above === head) return
      const offers = pair[y] ? [above] : Array.from({ length: 20 }, (_, n) => above + 1 + n).filter(i => i < this.old && !taken.has(i) && i !== head)
      const now = alive.map(c => valueOf(cells.get(c)))
      let by = 0
      const source = offers.find(i => {
        const was = alive.map(c => put[i][c] ?? null), other = now.map((v, n) => !equal(v, was[n])), first = other.indexOf(true)
        by = other.filter(o => o).length < 3 ? 0 : [1, 2, 3, -1, -2, -3].find(far => {
          const from = far > 0 ? first : first - far, to = far > 0 ? now.length - far : now.length
          let good = 0
          for (let n = from; n < to; n++) { if (!equal(was[n + far], now[n])) return false; if (other[n] && now[n] !== null) good++ }
          return good > 1
        })
        return by
      })
      if (source === undefined) return
      const more = this.table.rows[source].fields.length - this.width
      pair[y] = [source, true]; taken.add(source)
      if (!(by > 0 && more >= by || by < 0 && more <= by)) found.add(y)                     // else a row with a field too many or too few was repaired
    })
    return found
  }
  // chapter 9.5: do a few deleted or inserted cells explain what changed in this column?
  fewSteps(c, changed) {
    const { put, head } = this.table, like = this.likely(), known = this.rows.filter(r => r.source !== null && r.source !== head && !r.kind).sort((a, b) => a.source - b.source)
    const last = Math.max(-1, ...known.map(r => r.y)), at = r => JSON.stringify(like(c, valueOf(this.found[r.y].get(c))) ?? null)
    const cut = l => { while (l.at(-1) === 'null') l.pop(); return l }
    const old = cut(known.map(r => JSON.stringify(like(c, put[r.source][c] ?? null)))), now = known.map(at), below = cut(this.rows.filter(r => r.y > last && r.y < this.found.length).map(at))
    const enough = more => {                                         // the longest common part, only near the diagonal
      const list = cut([...now, ...more]), most = Math.min(10, Math.floor((changed + more.length - 1) / 2))
      if (Math.abs(list.length - old.length) > most) return false
      let line = Array.from({ length: list.length + 1 }, (_, k) => k)
      for (let i = 1; i <= old.length; i++) {
        const next = [i]
        for (let k = 1; k <= list.length; k++) next[k] = Math.abs(i - k) > most ? Infinity : old[i - 1] === list[k - 1] ? line[k - 1] : 1 + Math.min(line[k], next[k - 1])
        line = next
      }
      return line[list.length] <= most
    }
    return enough([]) || below.length > 0 && enough(below)
  }
  alone() {
    const { put, head, width } = this.table, moved = new Set(), like = this.likely()                      // first made to numbers, then sorted: still sorted alone
    if (span2(width).filter(c => this.now[c] && put.slice(head + 1, this.old).some(r => (r[c] ?? null) !== null)).length < 2) return      // a list with one column: a value is the whole row
    const places = Array.from({ length: width }, (_, c) => this.rows.filter(r => r.source !== null && r.source !== head && !r.kind && typeof r.cells[c] === 'object' && r.cells[c]
      && !equal(like(c, put[r.source][c] ?? null), like(c, valueOf(this.found[r.y].get(c))))))
    const values = l => l.map(v => JSON.stringify(v ?? null)).filter(v => v !== 'null').sort().join('\u0001')
    const whole = places.some(l => l.length >= 3) && places.every((_, c) => this.now[c] === null || this.found.length <= this.old
      && values(put.slice(0, this.old).map(r => like(c, r[c] ?? null))) === values(this.found.map(r => like(c, valueOf(r.get(c))))))      // nothing was typed at all
    for (const [c, here] of places.entries()) {
      const cells = here.map(r => [r.source, like(c, valueOf(this.found[r.y].get(c))), r.cells[c]])
      if (cells.length < 3 && !(whole && cells.length)) continue
      const old = i => i >= 0 && i < this.old && i !== head ? like(c, put[i][c] ?? null) : null, sorted = l => l.map(v => JSON.stringify(v)).sort()
      let pushed = false
      for (let far = -20; far <= 20 && !pushed; far++) { const n = far ? cells.filter(([i, v]) => v !== null && equal(old(i - far), v)).length : 0; pushed = n >= 3 && n * 5 >= cells.length * 4 }
      const before = count(cells.map(([i]) => JSON.stringify(old(i)))), after = cells.filter(([, v]) => v !== null).map(([, v]) => JSON.stringify(v)), kinds = count(after)
      const kept = [...kinds].reduce((sum, [v, n]) => sum + Math.min(n, before.get(v) ?? 0), 0)
      pushed ||= kept > 2 && kept * 5 >= after.length * 4 && kinds.size * 2 >= after.length
      pushed ||= this.fewSteps(c, cells.length)
      if (pushed || whole || equal(sorted(cells.map(([i]) => old(i))), sorted(cells.map(([, v]) => v)))) {
        moved.add(c); for (const [, , slot] of cells) question(slot, 'alone')
        for (const r of here) r.sure ||= r.cells.filter(s => typeof s === 'string' && s).length * 2 >= put[r.source].filter(v => v !== null).length
      }
    }
    if (!moved.size) return
    const only = i => put[i].every((v, c) => v === null || this.now[c] === null || moved.has(c))
    for (const row of this.rows) {
      if (row.source === null && !row.kind && [...this.found[row.y].keys()].every(c => moved.has(c))) row.kind = 'loose-row'
      row.stays = row.kind === 'emptied-row' && only(row.source)
    }
    let y = Math.max(this.found.length, ...this.rows.map(r => r.y + r.count))
    for (let i = Math.max(-1, ...this.rows.map(r => r.source ?? -1)) + 1; i < this.old; i++)
      if (put[i].some(v => v !== null) && only(i)) this.rows.push({ y: y++, source: i, sure: true, kind: 'emptied-row', count: 1, cells: [], more: new Map(), stays: true })
  }
  // chapter 10. answers: 'suggested', or a list of [kind, column, row or null, answer]
  result({ answers = 'suggested', order: sequence = 'old', rest = 'wait' } = {}) {
    const { table, now, sheet } = this, { text, head } = table, old = i => table.rows[i].fields
    const out = { open: 0, changed: [], added: [], removed: [], waiting: [] }, asked = []
    const ask = (kind, column, row, options, sure, item, source = null, count = 1) => {      // -> [answer, text]
      let answer = answers === 'suggested' && sure ? options[0] : null
      for (const r of answers === 'suggested' ? [] : [row, null]) {
        const a = answers.findLast(a => a[0] === kind && a[1] === column && a[2] === r)?.[3]
        answer ??= typeof a === 'object' ? !wholeRow.has(kind) && this.fits(a.text) ? ['text', a.text] : null : options.find(o => o[0] === a) ?? null
      }
      if (!answer) out.open++
      asked.push({ kind, column, item: { row, 'old row': source === null ? null : source + 1, old: '', now: '', ...item, options, suggested: sure ? options[0][0] : null, answer: answer && answer[0], text: answer && answer[1], ...count > 1 && { count } } })
      return answer ?? ['open', '']
    }
    const plain = (...list) => list.map(a => [a, ''])
    const inside = [...this.extra].filter(([x, e]) => ask('column', -x, null, plain('out', ...e.can ? ['in'] : []), true, { now: `${e.title} (${e.count})` })[0] === 'in').map(e => e[0])

    // 10.1: every field has its place, below its own title, in all rows the same
    const places = [...now.flatMap((x, c) => x ? [[x, c]] : []), ...inside.map(x => [x, -x])].sort((a, b) => a[0] - b[0])
    const make = (row, what) => {                                    // one row -> its line, its changes, and does it wait?
      const was = row.source === null ? [] : old(row.source), before = out.open, changed = [], more = new Map()
      let parts = []                                                 // [column in the sheet, field, old column or -column of a new one]
      if (what === 'keep') parts = was.map((f, c) => [now[c], f, c]).filter(p => p[0])
      else row.cells.forEach((s, c) => {
        if (s === null) return
        if (typeof s === 'string') return parts.push([now[c], s, c])
        const [how, t] = what === 'empty' ? ['new', ''] : s.ask ? ask(s.ask.ask, c + 1, row.y + 1, ...optionsOf(s.ask, s.old, row.sure), { old: s.old, now: s.now }, row.source) : ['new', s.text]
        if (s.old !== null && lineFeeds(t) === lineFeeds(s.old)) return parts.push([now[c], was[c] ?? this.field('', c), c])
        const field = this.field(t, c, s.old)
        parts.push([now[c], field, c])
        if (row.source !== null && what === 'new' && how !== 'open') changed.push({ row: row.y + 1, 'old row': row.source + 1, column: c + 1, old: s.old, new: textOf(field), how: s.formula && how === 'new' ? 'formula' : how, look: [] })
      })
      for (const x of inside) {
        const s = row.more.get(x)
        if (s) more.set(x, s.ask ? ask(s.ask.ask, -x, row.y + 1, ...optionsOf(s.ask, null, false), { old: null, now: s.now }, row.source)[1] : s.text)
      }
      // 10.1: a row had more fields than the others, and now nothing stands there
      if (what === 'new' && row.source > table.head && row.source !== null && !inside.length && was.some((f, c) => c >= this.width && now[c] && textOf(f)) && ![...this.found[row.y].keys()].some(c => c >= this.width)
        && !parts.some(p => p[2] >= this.width && textOf(p[1]))) parts = parts.filter(p => p[2] < this.width)
      const waits = out.open > before, blank = was.length === 1 && was[0] === '' && table.width > 1
      parts.sort((a, b) => a[0] - b[0])
      if (row.source !== null) while (parts.length && (blank || parts.at(-1)[2] >= was.length) && !textOf(parts.at(-1)[1])) parts.pop()      // an old row does not grow by empty fields
      let end = Math.max(0, ...parts.map(p => p[0]), ...[...more].filter(m => m[1] !== '').map(m => m[0]))      // a new field that was left empty makes no row longer
      if (end) for (const [x, c] of places.filter(p => p[0] > end)) { if (c >= 0) break; end = x }      // new columns directly behind the last field
      const have = new Map(parts.map(p => [p[0], p]))
      parts = places.filter(p => p[0] <= end).map(([x, c]) => have.get(x) ?? [x, c < 0 ? this.field(more.get(x) ?? '', null) : this.field('', c), c])
      let fields = parts.map(p => p[1])
      if (!fields.join('') && fields.length < 2) fields = was.length === 1 && was[0] === '' ? [''] : ['""']      // one empty field alone would look like no row at all
      const line = { source: row.source, y: what === 'new' ? row.y : null, fields, texts: fields.map(textOf), from: parts.map(p => p[2]) }
      const entry = row.source === null ? { row: row.y + 1, cells: line.texts, look: [], ...row.count > 1 && { count: row.count } } : null
      return { row, line, changed, entry, waits }
    }
    const asItWas = source => make({ source, more: new Map() }, 'keep').line

    let gone = new Set(Array.from({ length: this.old }, (_, i) => i)), lines = []
    // chapter 7: a row that has something only in new columns is a row of its own when one of them goes in, else an empty one
    const list = []
    for (const r of this.rows) {
      const cells = inside.filter(x => r.more.has(x)).map(x => sheet.rows.get(r.y + 1).get(x)), row = { ...r }, before = list.at(-1)
      if (r.kind === 'blank-row' && cells.length) row.kind = cells.some(overMany) ? 'total-row' : 'loose-row'
      else if (r.kind === 'blank-row' && r.y >= this.found.length) continue
      else if (r.kind === 'blank-row' && before?.kind === 'blank-row' && before.y + before.count === r.y) { before.count += r.count; continue }
      list.push(row)
    }
    const all = list.map(row => {
      let what = 'new'
      if (row.kind) {
        const shows = [...row.cells.map(s => s && typeof s === 'object' ? s.now : textOf(s ?? '')), ...inside.filter(x => row.more.has(x)).map(x => row.more.get(x).now)].join(table.sep)
        const options = { 'blank-row': ['out', 'empty'], 'emptied-row': row.stays ? ['keep', 'out', 'empty'] : ['out', 'empty', ...row.sure ? ['keep'] : []], 'shifted-row': ['keep', 'new'] }[row.kind] ?? ['out', 'new']
        what = ask(row.kind, null, row.y + 1, plain(...options), true, { old: row.source !== null ? text[row.source].join(table.sep) : '', now: row.kind === 'blank-row' ? '' : shows }, row.source, row.count)[0]
      }
      if (what === 'out' || what === 'open' && row.source === null) return { row, line: null, changed: [], waits: what === 'open' }
      gone.delete(row.source)
      return make(row, what === 'open' ? 'keep' : what)              // an emptied row with an open question stays as it was, and nothing waits for it
    })
    // 10.3: while a new row waits, or one that is perhaps another one than we think, no row comes and none goes, and none gets another name
    const known = r => r.source !== null && r.sure && r.cells.some(s => typeof s === 'string' && textOf(s)) && (this.name < 0 || r.source === head || typeof r.cells[this.name] === 'string'), row = i => ({ 'old row': i + 1, cells: text[i] })
    const together = all.some(a => a.waits && !known(a.row)) && (gone.size > 0 || all.some(a => a.line && a.changed.length && !known(a.row)))
    for (const { row, line, changed, entry, waits } of all) {
      if (!line) continue
      if (!waits && !(together && !known(row))) {
        out.changed.push(...changed)
        if (entry) out.added.push(entry)
        for (let n = 0; n < row.count; n++) lines.push(row.source === null ? { ...line, y: row.y + n } : line)
        continue
      }
      out.waiting.push(...changed, ...entry ? [entry] : [])
      if (row.source === null) continue
      line.from.forEach((c, k) => { if (c < 0 && c !== null && line.texts[k]) out.waiting.push({ row: row.y + 1, 'old row': row.source + 1, column: -c, old: '', new: line.texts[k], how: 'new', look: [] }) })
      lines.push(asItWas(row.source))
    }
    if (together) {                                                  // each one behind the old row that was before it
      out.waiting.push(...[...gone].map(row))
      for (const i of gone) {
        const before = lines.map(l => l.source).filter(s => s !== null && s < i), at = before.length ? lines.findIndex(l => l.source === Math.max(...before)) + 1 : 0
        lines.splice(at, 0, asItWas(i))
      }
      gone = new Set()
    }
    if (this.head !== 'fine' && !(this.head === 'moved' && sequence === 'old') && ['top', 'open'].includes(ask('head', null, null, plain('top', 'new'), true, { now: this.head }, head)[0])) {
      const top = lines.find(l => l.source === head) ?? asItWas(head)
      gone.delete(head)
      lines = lines.filter(l => l !== top)
      const first = lines.findIndex(l => l.texts.some(t => t))
      lines.splice(first < 0 ? lines.length : first, 0, top)
    }
    out.removed = [...gone].map(row)
    // 10.2: the order
    const sources = lines.map(l => l.source).filter(s => s !== null), end = table.rows.slice(this.old).map((_, i) => asItWas(this.old + i))
    out.moved = sources.length - longestRise(sources).length
    out['moved by'] = out.moved ? this.sortedBy(sources) : null
    if (sequence === 'old') lines = this.oldOrder(lines, out, sources)
    lines.push(...end)
    // 10.4: line ends
    const ends = lines.map(l => (l.source !== null && table.rows[l.source].end) || this.end), last = lines.at(-1)?.fields
    if (last && !table.rows.at(-1)?.end && !(last.length === 1 && last[0] === '')) ends[ends.length - 1] = ''
    this.looks(out, lines)
    const [warnings, notes] = this.told(out, lines, sequence), waits = out.open > 0 && rest === 'wait'
    const questions = [...count(asked.map(a => a.kind + ' ' + (a.column ?? 0))).keys()].map(k => k.split(' ')).sort((a, b) => order.indexOf(a[0]) - order.indexOf(b[0]) || (a[1] < 0) - (b[1] < 0) || Math.abs(a[1]) - Math.abs(b[1]))
      .map(([kind, c]) => ({ kind, column: +c || null, items: asked.filter(a => a.kind === kind && (a.column ?? 0) === +c).map(a => a.item) }))
    return { text: waits ? null : table.prefix + lines.map((l, i) => l.fields.join(table.sep) + ends[i]).join(''), ...out, order: sequence, 'columns added': inside, questions, warnings, notes }
  }
  oldOrder(lines, out, sources) {                                    // 10.2: a new row stays behind the row above it. In a sorted sheet that needs a reason
    const { text, head } = this.table, by = out['moved by']?.column, mixed = by || out.moved * 2 > sources.length
    const inFile = [...sources].sort((a, b) => a - b), follows = i => inFile.find(s => s > i) ?? null
    const kind = l => { const t = l?.texts[l.from.indexOf(by - 1)] ?? ''; return asNumber(t) ? asNumber(t)[0] : t.toLowerCase() }
    const groups = new Map([[-1, []], ...inFile.map(s => [s, []]), ['end', []]])
    let at = -1
    const stays = n => {                                             // the row below still follows the one above
      const below = lines.slice(n).find(o => o.source !== null)
      return at !== 'end' && below !== undefined && follows(at) === below.source
    }
    lines.forEach((l, n) => {
      if (l.source !== null) at = l.source
      else if (at === -1 && this.head === 'moved' || mixed && !stays(n) && !(by && n && kind(l) !== '' && kind(l) === kind(lines[n - 1]))) at = 'end'
      groups.get(at).push(l)
    })
    const all = [...groups.values()].flat(), entries = out.added
    out.added = []
    let last = null                                                  // the list names the new rows as they stand in the file, empty ones together
    for (const l of all) {
      const entry = l.source === null ? entries.find(e => l.y + 1 >= e.row && l.y + 1 < e.row + (e.count ?? 1)) : null, before = out.added.at(-1)
      if (entry && entry === last && before.row + (before.count ?? 1) === l.y + 1) before.count = (before.count ?? 1) + 1
      else if (entry) out.added.push({ row: l.y + 1, cells: entry.cells, look: [] })
      last = entry
    }
    return all
  }
  sortedBy(sources) {                                                // 10.2: the first column in which the rows are in order now, and were not before
    const { text, width, head } = this.table, body = sources.filter(s => s > head), collate = (a, b) => a < b ? -1 : a > b ? 1 : 0
    const rank = t => t === '' ? [2] : asNumber(t) ? [0, asNumber(t)[0]] : [1, t.toLowerCase()], by = (a, b) => a[0] - b[0] || collate(a[1], b[1])
    for (let c = 0; c < width; c++) {
      const at = list => list.map(s => rank(text[s][c] ?? '')), after = at(body), before = at([...body].sort((a, b) => a - b))
      for (const down of [false, true]) {
        const rises = l => l.every((v, i) => !i || v[0] === 2 || (down ? by(l[i - 1], v) >= 0 : by(l[i - 1], v) <= 0))
        if (after.some(v => by(v, after[0])) && rises(after) && !rises(before)) return { column: c + 1, down }
      }
    }
    return null
  }
  looks(out, lines) {                                                // 11.3: what comes first in the list
    const { table, facts, now, sheet } = this, { text, put, head } = table
    const name = nameColumn(put.slice(head + 1, this.old))
    const names = count(name < 0 ? [] : lines.flatMap(l => l.texts.filter((_, k) => l.from[k] === name)))
    const strange = (t, c) => {
      const f = facts[c], year = f.year(t)
      return [...f.usual && aCode.test(t) && t.length !== f.usual || f.short && barcode.test(t) ? [['length']] : [], ...year && (year < f.years[0] - 10 || year > f.years[1] + 10) ? [['year']] : [], ...atEdge.test(t) && !f.edges ? [['edge']] : []]
    }
    for (const c of out.changed) {
      const a = asNumber(c.old)?.[0], b = asNumber(c.new)?.[0], title = table.titles && c['old row'] === head + 1, x = c.column - 1, add = (...l) => c.look.push(l)
      let more = c.new && !title ? strange(c.new, x) : []
      if (title) add('title'); else if (!c.new) add('empty'); else if (x === name && names.get(c.new) > 1) add('twice')
      if (a && b !== undefined && !title && !more.some(m => m[0] === 'length')) {
        if (!b) add('zero')
        else if (a < 0 !== b < 0) add('sign')
        else if (Math.abs(b) >= 10 * Math.abs(a)) add('high', +rounded(Math.abs(b / a), 0))
        else if (Math.abs(a) >= 10 * Math.abs(b)) add('low', +rounded(Math.abs(a / b), 0))
      }
      if (c.new && c.old.replace(/\p{White_Space}/gu, '') === c.new.replace(/\p{White_Space}/gu, '')) { add('space'); more = more.filter(m => m[0] !== 'edge') }
      c.look.push(...more)
      if (c.new.includes('\n') && !c.old.includes('\n')) add('break')
      if (sheet.hidden.has(c.row) || sheet.hiddenColumns.has(now[x])) add('hidden')
    }
    const equal = rows => count(rows.filter(r => r.some(t => t)).map(r => JSON.stringify(r))), alone = name < 0 && Math.max(0, ...equal(text.slice(head + 1, this.old)).values()) === 1, rows = equal(lines.map(l => l.texts))
    for (const a of out.added) {
      const line = lines.find(l => l.source === null && l.y === a.row - 1)
      if (alone && rows.get(JSON.stringify(a.cells)) > 1) a.look.push(['twice'])
      line?.texts.forEach((t, k) => {
        const c = line.from[k]
        if (t && c !== null && c >= 0) for (const m of [...c === name && names.get(t) > 1 ? [['twice']] : [], ...strange(t, c)]) if (!a.look.some(l => l[0] === m[0])) a.look.push(m)
      })
    }
  }
  told(out, lines, sequence) {                                                 // 10.6
    const { table } = this, total = this.old - table.head - 1, gone = out.removed.length, warnings = [...this.warnings], notes = [...this.notes]
    if (gone >= 3 && gone * 2 > total || gone >= 10 && gone * 5 > total) warnings.push(['many-removed', gone, total])
    const rows = new Set(out.changed.map(c => c['old row'])).size, columns = new Set(out.changed.map(c => c.column)).size
    if (rows >= 10 && rows * 2 > total && columns * 2 > table.width) warnings.push(['most-changed', rows, total])
    if (out.moved && sequence === 'old') {                             // the rows stand in another order, and some had a double: which one was it?
      const value = i => JSON.stringify(table.put[i].map((v, c) => this.now[c] ? v ?? null : null)).replace(/(,?null)*]$/, ']')
      const equal = count(Array.from({ length: this.old }, (_, i) => i).filter(i => i > table.head).map(value))
      const twins = [...new Set([...out.changed, ...out.removed].map(r => r['old row'] - 1))].filter(i => i > table.head && value(i) !== '[]' && equal.get(value(i)) > 1).length
      if (twins) warnings.push(['equal-rows', twins])
    }
    const fields = lines.flatMap(l => l.fields), old = table.rows.flatMap(r => r.fields), ascii = t => /^[\0-\x7f]*$/.test(t)
    const first = (what, has) => { const n = fields.filter(has).length; if (n && !old.some(has)) notes.push([what, n]) }
    first('first-quotes', f => f[0] === '"'); first('first-breaks', f => f.includes('\n'))
    if (this.letters === 'utf-8' && !this.mark) first('first-letters', f => !ascii(f))
    return [warnings, notes]
  }
}
const overMany = cell => /[:[]/.test(cell[4] ?? '')                   // a formula over several cells
const wholeRow = new Set(['head', 'column', 'shifted-row', 'emptied-row', 'blank-row', 'total-row', 'loose-row'])
const question = (slot, kind) => { const a = slot.ask; slot.ask = { ask: kind, new: !a ? slot.text : ['new', 'form'].includes(a.lead) ? a[a.lead] : a.new, form: null, lead: 'keep' }; slot.text = null }
const oldResult = slot => {                                          // Excel calculates by hand: a result can be an old one, whatever else is to say about it
  if (!slot.formula || slot.ask && !slot.ask.new && !slot.ask.form) return
  if (slot.ask) slot.ask = { ...slot.ask, ask: 'stale', lead: 'keep' }
  else question(slot, 'stale')
}

// ---------------------------------------------------------------- the files

const counts = {}
let wrong = 0, alone = 0
function check(file, name, got, want) {
  counts[file] = (counts[file] ?? 0) + 1
  if (isDeepStrictEqual(got, want)) return
  if (++wrong > 12) return
  console.log(`${file}, ${name}`.slice(0, 700))
  const all = v => v && typeof v === 'object' && !Array.isArray(v) ? v : { is: v }, [a, b] = [all(got), all(want)]
  for (const k of a.refused || b.refused ? ['refused', 'result'] : new Set([...Object.keys(a), ...Object.keys(b)])) if (!isDeepStrictEqual(a[k], b[k])) console.log(`  ${k}\n    got  ${JSON.stringify(a[k])?.slice(0, 400)}\n    want ${JSON.stringify(b[k])?.slice(0, 400)}`)
}
const attempt = f => { try { return f() } catch (e) { if (e instanceof Refused) return { refused: e.code, facts: e.facts }; throw e } }
const groups = load('4-numbers.json').groups, group = start => Object.entries(groups).find(([k]) => k.startsWith(start))[1], builtIn = Object.fromEntries(group('built in'))

const sha256 = data => createHash('sha256').update(data).digest('hex')
const encode = (text, letters) => letters in tables ? Buffer.from([...text].map(l => tables[letters].indexOf(l))) : letters === 'utf-8' ? Buffer.from(text) : letters === 'utf-16le' ? Buffer.from(text, 'utf16le') : Buffer.from(text, 'utf16le').swap16()
function zip(parts) {                                                // { name: bytes } -> a packed file
  const files = [], list = []
  let at = 0
  for (const [name, bytes] of Object.entries(parts)) {
    const packed = deflateRawSync(bytes), n = Buffer.from(name), head = Buffer.alloc(46)
    for (const [place, value] of [[0, 0x02014b50], [16, crc32(bytes)], [20, packed.length], [24, bytes.length], [42, at]]) head.writeUInt32LE(value, place)
    for (const [place, value] of [[4, 20], [6, 20], [8, 0x800], [10, 8], [28, n.length]]) head.writeUInt16LE(value, place)
    files.push(Buffer.from('504b0304', 'hex'), head.subarray(6, 32), n, packed); list.push(head, n)
    at += 30 + n.length + packed.length
  }
  const end = Buffer.alloc(22), middle = Buffer.concat(list)
  for (const [place, value] of [[0, 0x06054b50], [12, middle.length], [16, at]]) end.writeUInt32LE(value, place)
  end.writeUInt16LE(list.length / 2, 8); end.writeUInt16LE(list.length / 2, 10)
  return Buffer.concat([...files, middle, end])
}
function partsOf(parts) {                                            // as they stand in the JSON files -> { name: bytes }
  const out = {}
  for (const [name, text] of Object.entries(parts)) {
    const [plain, how] = name.split('|')
    if (how === 'spaces') out[plain] = Buffer.from(out[plain].toString().replace('<sst', ' '.repeat(text) + '<sst'))
    else if (text !== null) out[plain] = Buffer.from(text, how === '64' ? 'base64' : 'utf8')
    else delete out[plain]
  }
  return out
}
function reviewOf(csv, packed, { system, allowed, limits } = {}) {
  const read = readText(csv, system), all = { ...usual, ...limits }
  return new Review(new Workbook(unzip(packed, all), builtIn, all), new Table(read.text), { ...read, sha: sha256(csv), allowed })
}
function reportOf(csv, review, options) {                            // -> [the new CSV, the report]
  const { text, ...rest } = review.result(options), bytes = text === null ? null : Buffer.concat([Buffer.from(review.mark, 'hex'), encode(text, review.letters)])
  return [bytes, { result: !bytes ? 'waits' : bytes.equals(csv) ? 'same' : 'changed', sha256: bytes && sha256(bytes), ...rest }]
}
const short = cell => { const l = cell[0] === 'n' ? ['n', +cell[1], ...cell.slice(2)] : [...cell]; while (l.length > 2 && !l.at(-1) && l.at(-1) !== 0) l.pop(); return l }

// one line of 10-generated.jsonl.gz or 8-attacks.jsonl.gz
function fields(c, file) {
  const got = attempt(() => { const t = split(c.csv); return { separator: t.sep, prefix: t.prefix, raw: t.rows.map(r => r.fields), texts: t.rows.map(r => r.fields.map(textOf)), ends: t.rows.map(r => r.end) } })
  check(file, c.name ?? JSON.stringify(c.csv), got.refused && !c.facts ? { refused: got.refused } : got, c.refused ? { refused: c.refused, ...c.facts && { facts: c.facts } } : { separator: c.separator, prefix: c.prefix, raw: c.raw, texts: c.texts ?? c.raw, ends: c.ends })
}
function trip(c, file) {                                             // a sheet without a workbook
  const table = new Table(c.csv), rows = new Map()
  c.sheet?.forEach((row, y) => {                                     // 5: the old row 5 as we put it. [5, { 3: cell }]: with another cell. [null, ...]: a new row
    const [source, others] = Array.isArray(row) ? row : [row, {}], cells = new Map()
    if (source) table.put[source - 1].forEach((v, x) => { if (v !== null) cells.set(x + 1, [typeof v === 'number' ? 'n' : 's', v, '', null, null]) })
    for (const [x, cell] of Object.entries(others)) {
      if (!cell) { cells.delete(+x); continue }
      const [kind, v, look = '', places = null, formula = null] = cell
      cells.set(+x, [kind, kind === 'n' ? +v : v, look, places, formula])
    }
    if (cells.size) rows.set(y + 1, cells)
  })
  const sheet = { rows, merged: [], hidden: new Set(), hiddenColumns: new Set(), table: false, spilled: new Map() }, book = { names: [], sheets: [['', '']], shift: 0, byHand: false, sheet: () => sheet }
  const review = new Review(book, table, { ...c, places: { part: '', now: table.forms.map((_, x) => x + 1) } }), r = review.result(c)
  const got = { separator: table.sep, titles: table.titles, forms: table.forms.map(f => f.number ? f.decimals : f.why), new: r.text, clear: r.questions.length ? review.result({ answers: [], order: c.order, rest: 'stay' }).text : undefined,
    changed: r.changed.map(x => [x.row, x['old row'], x.column, x.old, x.new, x.how, ...x.look.map(l => l.join(' '))]), rows: [r.added.length, r.removed.map(x => x['old row']), r.moved],
    asked: r.questions.map(q => [q.kind, q.column, q.items.map(i => [i.row, i.options, i.suggested])]), said: [...r.warnings, ...r.notes] }
  check(file, JSON.stringify(c.csv) + ' ' + JSON.stringify(c.sheet), got, { separator: c.separator, titles: c.titles ?? true, forms: c.forms, new: c.new, clear: c.clear, changed: c.changed ?? [], rows: c.rows, asked: c.asked ?? [], said: c.said ?? [] })
}
function attack(c, file) {                                           // a CSV and the parts of a workbook
  const csv = 'csv64' in c ? Buffer.from(c.csv64, 'base64') : Buffer.from(c.csv), got = attempt(() => {
    const [bytes, report] = reportOf(csv, reviewOf(csv, zip(partsOf(c.parts)), c), c)
    return { new: bytes && bytes.toString('base64'), ...report }
  })
  if (c.damaged && (got.refused || c.refused)) {                      // two readers may stumble over different things: a refusal is never wrong
    if (!got.refused || !c.refused) alone++
    return check(file, c.name, 0, 0)
  }
  check(file, c.name + (c.damaged ? ', damaged: ' + c.damaged : ''), got.refused ? { refused: got.refused } : got, c.refused ? { refused: c.refused } : { new: 'new64' in c ? c.new64 : c.new === null ? null : Buffer.from(c.new).toString('base64'), ...c.report })
}
const packed = (path, file) => { for (const c of lines(path)) (c.t === 'fields' ? fields : c.t === 'trip' ? trip : attack)(c, file) }

const checks = {
  '1-letters.json': file => {
    for (const c of load(file).cases) check(file, c.name, attempt(() => readText(Buffer.from(c.bytes, 'base64'), c.system)), 'refused' in c ? { refused: c.refused, facts: c.facts } : { letters: c.letters, mark: c.mark, how: c.how, text: c.text })
  },
  '2-fields.json': file => { for (const c of load(file).cases) fields(c, file) },
  '3-cells.json': file => {
    const all = load(file)
    for (const c of all.cases) {
      if (c['csv parts']) {
        const text = c['csv parts'].map(p => Array.isArray(p) ? p[0].repeat(p[1]) : p).join('')
        check(file, c.name, attempt(() => { new Table(text); return true }), c.fits ? true : { refused: c.refused, facts: c.facts })
      } else if ('csv' in c) {
        const t = new Table(c.csv)
        check(file, c.name, { titles: t.titles, forms: t.forms.map(f => f.number ? ['number', f.decimals] : ['text', f.why, f.row]), rtl: t.rightToLeft(), cells: t.cells() }, { titles: c.titles, forms: c.forms, rtl: c['right to left'], cells: c.cells })
      }
    }
    for (const [name, want] of all.sheet_names) check(file, 'sheet ' + name, sheetName(name), want)
  },
  '4-numbers.json': file => {
    const small = { as_number: asNumber, number_text: numberText, rounded, day_text: dayText, look_of: lookOf, plain_text: plainText, column_letters: lettersOf }
    for (const [name, f] of Object.entries(small)) for (const c of group(name)) check(file, name + ' ' + JSON.stringify(c), f(...c.slice(0, -1)), c.at(-1))
  },
  '5-decide.json': file => {
    for (const c of load(file).cases) {
      const f = new Facts(new Table('n,title\r\n' + (c.texts.length ? c.texts : ['']).map(x => `x,"${x}"\r\n`).join('')), 1)
      for (const [cell, want] of c.cells) {
        const got = decide(cell, f, c.old, c.title, c.shift ?? 0), [options, sure] = typeof got === 'string' ? [] : optionsOf(got, c.old, true)
        check(file, `${c.name}, old ${JSON.stringify(c.old)}${c.title ? ' (title)' : ''}, ${JSON.stringify(cell)}`, options ? { ask: got.ask, options, suggested: sure ? options[0][0] : null } : got, want)
      }
    }
  },
  '6-rows.json': file => {
    for (const c of load(file).cases) check(file, `${c.name} ${JSON.stringify(c.old)} ${JSON.stringify(c.new)}`, matchRows(c.old, c.new, c.titles ? 0 : -1).map(p => p && (p[1] ? [p[0] + 1] : [p[0] + 1, 'guess'])), c.pairs)
  },
  '7-reader.json': file => {
    const all = load(file), csv = Buffer.from(all.csv)
    for (const c of all.cases) {
      const got = attempt(() => {
        const review = reviewOf(csv, c.book64 !== undefined ? Buffer.from(c.book64, 'base64') : zip(partsOf({ ...all.base, ...c.parts })), c), [bytes] = reportOf(csv, review, {})
        return { cells: [...review.sheet.rows].map(([y, r]) => [y, [...r].map(([x, cell]) => [x, ...short(cell)])]), new: bytes && bytes.toString() }
      })
      check(file, c.name, got.refused ? { refused: got.refused } : got, c.refused ? { refused: c.refused } : { cells: c.cells.map(([y, r]) => [y, r.map(([x, ...cell]) => [x, ...short(cell)])]), new: c.new })
    }
  },
  '8-attacks.jsonl.gz': file => packed(here(file), file),
  '9-real-excel.json': file => {
    const read = name => { const data = readFileSync(here('real-excel/' + name)); return name.endsWith('.gz') ? gunzipSync(data) : data }
    for (const c of load(file).cases) {
      let book = read(c.book)
      if (c.book.endsWith('.json')) {                                // the parts of another workbook, with a few texts replaced
        const patch = JSON.parse(book), parts = Object.fromEntries(unzip(read(patch.from)))
        for (const [name, list] of Object.entries(patch.parts)) for (const [a, b] of list) parts[name.toLowerCase()] = Buffer.from(parts[name.toLowerCase()].toString().replace(a, () => b))
        book = zip(parts)
      }
      const csv = read(c.csv)
      check(file, `${c.book}, ${c.order ?? 'old'}`, attempt(() => reportOf(csv, reviewOf(csv, book), c)[1]), c.report)
    }
  },
  '10-generated.jsonl.gz': file => packed(here(file), file),
  '16-books.jsonl.gz': file => packed(here(file), file),
  '18-two-doubts.jsonl.gz': file => packed(here(file), file),
}
const more = process.argv[2]                                         // the cases of this file only, made by make_vectors.py --more or books.py
if (more) packed(more, more); else for (const [file, run] of Object.entries(checks)) run(file)
console.log(counts, wrong ? `${wrong} WRONG` : 'all right', alone ? `(${alone} damaged workbooks were refused by one program only)` : '')
process.exitCode = wrong ? 1 : 0
