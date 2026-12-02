import { useState, useMemo, type KeyboardEvent, type ReactNode } from 'react';
import { Stage, Window, Row, Button, Kbd } from './kit';
import { Search, ChevronRight, ChevronDown, ChevronUp, ArrowRight, AudioLines, BookOpen, Users, Cpu, X, Keyboard } from 'lucide-react';
import profile from '../../profiles/mw5mercs.default.ru.json';
import './profile-hints.css';

type Command = { name: string; title: string; description?: string; category: string; phrase_variations: string[]; action: { key: string }; order?: boolean };
const order = profile.commands[0];
const subjects = order.subjects!;
const commands: Command[] = profile.commands.flatMap<Command>(c => c.directives
  ? c.directives.map(d => ({ ...d, category: c.category!, order: true }))
  : [{ ...c, category: c.category! }]) as Command[];
const groups = [...new Set(commands.map(c => c.category))];
const normalize = (s: string) => s.toLowerCase().replaceAll('ё', 'е');

function activate(action: () => void) {
  return { tabIndex: 0, onClick: action, onKeyDown: (e: KeyboardEvent) => {
    if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); action(); }
  }};
}
function Control({ children, onClick, ...rest }: { children?: ReactNode; onClick: () => void; [key: string]: any }) {
  return <Button {...activate(onClick)} {...rest}>{children}</Button>;
}

export default function ProfileHints() {
  const [group, setGroup] = useState(groups[0]);
  const [query, setQuery] = useState('');
  const [selected, setSelected] = useState(commands[0].name);
  const [subjectIndex, setSubject] = useState(0);
  const [expanded, setExpanded] = useState(false);
  const [closed, setClosed] = useState(false);
  const [showDetail, setShowDetail] = useState(false);
  const found = useMemo(() => commands.filter(c => query.trim()
    ? normalize([c.title, c.description, ...c.phrase_variations, c.action.key, ...(c.order ? subjects.flatMap(s => s.phrase_variations) : [])].join(' ')).includes(normalize(query.trim()))
    : c.category === group), [group, query]);
  const current = found.find(c => c.name === selected) ?? found[0];
  const subject = subjects[subjectIndex];
  const phrase = current ? (current.order ? `${subject.phrase_variations[0]}, ${current.phrase_variations[0]}` : current.phrase_variations[0]) : '';
  const chooseGroup = (value: string) => {setGroup(value);setQuery('');setExpanded(false);setShowDetail(false);};
  return <Stage width={1060} height={720} compact={{below:800,width:358,height:740}} theme="dark" fidelity="realistic" className="mc-hints" tokens={{
    '--ss-font':'"Segoe UI", sans-serif','--ss-surface':'#12191d','--ss-canvas':'#0e1316','--ss-chrome':'#12191d',
    '--ss-raised':'#1d292f','--ss-text':'#d5dde0','--ss-text-strong':'#f1f5f6','--ss-text-faint':'#aeb9bd',
    '--ss-accent':'#f1bb4d','--ss-accent-soft':'#302817','--ss-accent-text':'#ffda86','--ss-line':'#3a4a52',
    '--ss-icon':'#aeb9bd','--ss-icon-faint':'#86949a','--ss-radius-window':'6px','--ss-radius-md':'4px','--ss-radius-sm':'4px',
  }}>{(_s, _rect, layout) => closed ? <div className="mh-closed"><BookOpen size={28}/><div>Справочник закрыт</div><Control onClick={() => setClosed(false)}>Открыть снова</Control></div> :
    <Window className="mh-window" onKeyDown={e => {if(e.key === 'Escape') setClosed(true);}}>
      <div className="mh-header">
        <div><div className="mh-eyebrow">MECH-COMM / ПОДГОТОВКА К ВЫХОДУ</div><div className="mh-title">Справочник команд</div><div className="mh-profile">MechWarrior 5: Mercenaries <span>Русский · стандартный профиль</span></div></div>
        <Control size="large" variant="ghost" aria-label="Закрыть справочник" onClick={() => setClosed(true)} icon={<X size={18}/>}/>
      </div>
      <div className="mh-toolbar">
        <label className="mh-search"><Search size={18}/><input aria-label="Найти команду" type="search" placeholder="Найти действие, фразу или клавишу…" value={query} onChange={e => {setQuery(e.target.value);setExpanded(false);setShowDetail(false);}}/></label>
        <span className="mh-total">{commands.length} команд в профиле</span>
      </div>
      <div className="mh-workspace" data-detail={showDetail || undefined}>
        <nav className="mh-nav" aria-label="Группы команд">
          <div className="mh-label">РАЗДЕЛЫ</div>
          {groups.map((g,i) => <Row key={g} role="button" {...activate(() => chooseGroup(g))} aria-pressed={!query && group===g} selected={!query && group===g} pad={12} lead={i===0?<Users size={16}/>:<Cpu size={16}/>} title={g} meta={commands.filter(c => c.category===g).length}/>)}
          <div className="mh-guide"><BookOpen size={18}/><div>Что сказать<br/>в игре</div><p>Выберите команду, чтобы увидеть, что сказать и какие клавиши будут нажаты.</p></div>
        </nav>
        <section className="mh-list" aria-label="Команды">
          <div className="mh-list-head"><div className="mh-label">{query ? 'РЕЗУЛЬТАТЫ ПОИСКА' : group.toUpperCase()}</div><span role="status">{found.length}</span></div>
          {found.map(c => <Row key={c.name} role="button" {...activate(() => {setSelected(c.name);setExpanded(false);setShowDetail(true);})} aria-pressed={current?.name===c.name} selected={current?.name===c.name && (layout === 'wide' || showDetail)} pad={12} title={c.title} subtitle={c.order ? 'Адресат + приказ' : c.phrase_variations[0]}><ChevronRight size={16}/></Row>)}
          {!found.length && <div className="mh-empty">Ничего не найдено<p>Попробуйте «цель», «фонари» или «F1».</p><Control onClick={() => setQuery('')}>Сбросить поиск</Control></div>}
        </section>
        {current && <section className="mh-detail" aria-label="Подсказка по команде" key={current.name}>
          {layout === 'compact' && <Control variant="ghost" onClick={() => setShowDetail(false)}>← К списку команд</Control>}
          <div className="mh-detail-title">{current.title}</div>
          <p className="mh-description">{current.description}</p>
          {current.order && <div className="mh-recipient"><div className="mh-label">КОМУ ОТДАТЬ ПРИКАЗ</div><div className="mh-subjects">{subjects.map((s,i) => <Control key={s.name} variant={subjectIndex===i?'primary':'secondary'} onClick={() => {setSubject(i);setExpanded(false);}} aria-pressed={subjectIndex===i}>{i===0?'Весь отряд':`${i}-й боец`}</Control>)}</div></div>}
          <div className="mh-say"><div className="mh-label"><AudioLines size={16}/> СКАЖИТЕ</div><div className="mh-phrase">«{phrase}»</div><div className="mh-say-caption">{current.order ? 'Адресат и приказ — одной фразой' : 'Одна фраза — одно действие'}</div></div>
          <div className="mh-keys"><Keyboard size={17}/><div><div className="mh-label">КЛАВИШИ В ИГРЕ</div><div className="mh-key-chain">{current.order && <><Kbd keys={[subject.action.key.toUpperCase()]} /><ArrowRight size={16}/></>}<Kbd keys={[current.action.key.toUpperCase()]} /><span>{current.order ? 'последовательно' : 'нажатие'}</span></div></div></div>
          <div className="mh-alternatives"><Control variant="secondary" trailingIcon={expanded ? <ChevronUp size={14}/> : <ChevronDown size={14}/>} onClick={() => setExpanded(!expanded)} aria-expanded={expanded}>{expanded?'Скрыть варианты':`Другие варианты фразы · ${current.phrase_variations.length-1}`}</Control>{expanded && <div className="mh-variants">{current.phrase_variations.slice(1).map(p => <div key={p}>{p}</div>)}</div>}</div>
          {current.order && expanded && <p className="mh-footnote">Варианты относятся к приказу. В начале назовите адресата: «{subject.phrase_variations[0]}».</p>}
        </section>}
      </div>
      <footer className="mh-footer"><span><BookOpen size={16}/> Просмотр команд не отправляет нажатия в игру</span><Control onClick={() => setClosed(true)}>Закрыть</Control></footer>
    </Window>
  }</Stage>;
}
