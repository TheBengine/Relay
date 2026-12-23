# Carrying a part over from TypeScript

The aim is a window nobody can tell from the present one. Copy behaviour line
by line; do not improve, simplify or redesign it. What you may leave out is
only what `docs/INVENTORY.md` lists as left out (mobile layouts, premium,
Fluxer accounts, ...), and then the branch, not the whole component.

Source: the patched client in `$RW_HOME/src`, the npm packages it stands on in
`$RW_HOME/libs` (both from `scripts/setup.sh`). `@app/x` is `fluxer_app/src/x`, `@fluxer/x` is `packages/x`.

## Where things go

- One Rust file per TypeScript file, same name in snake_case, module path as in
  the source (`features/channel/components/MemberListItem.tsx` becomes
  `area-people/src/channel/member_list_item.rs`). First line:
  `// SPDX-License-Identifier: AGPL-3.0-or-later`, then
  `// From fluxer_app/src/features/channel/components/MemberListItem.tsx`.
- Below that, comments only where the code needs one. Files over 600 lines are split.
- A crate never uses a crate of another area. What one area opens in another
  goes through a **slot** in `state::slots`: `slots::USER_PROFILE.call(UserProfile { user })`.
  The owner fills it in its `register()`. An empty slot does nothing except a console warning.
- Nobody edits another package's files. Something missing in `ui`, `state` or
  `base`: add it there if it is small and belongs there (say so in STATUS).

## Components

```tsx
export const Row: React.FC<RowProps> = observer(({user, isOwner = false, onPick, children, ...rest}) => {
	const [open, setOpen] = useState(false);
	const ref = useRef<HTMLButtonElement>(null);
	const label = useMemo(() => long(user), [user]);
	useEffect(() => { const t = setTimeout(..., 50); return () => clearTimeout(t); }, [open]);
	return (
		<button ref={ref} type="button" className={clsx(styles.row, open && styles.open)} style={{width: 40, '--c': color}}
			aria-expanded={open} onClick={(e) => { e.preventDefault(); setOpen(true); onPick?.(user); }} {...rest} data-flx="a.b.row">
			{isOwner && <CrownIcon size={16} />}
			{items.map((item) => <Item key={item.id} item={item} />)}
			{children}
		</button>
	);
});
```

```rust
use css::Row as styles;          // same class names, spelled as in the .module.css
use view::prelude::*;

#[component]
pub fn Row(
    user: Rc<User>,                       // required: `jsx!` does not compile without it
    #[default(3)] size: u32,              // a default; Option, bool, Node need none (None, false, nothing)
    is_owner: bool,
    on_pick: Option<Callback<Rc<User>>>,
    children: Node,
    #[rest] rest: Attrs,                  // data-*, aria-* and what a wrapper added (cloneElement)
) -> Node {
    let open = use_state(|| false);
    let node = use_ref(|| None::<web::HtmlButtonElement>);
    let label = use_memo(user.id, || long(&user));
    use_effect(open.get(), move || Timer::after(50, move || ...));   // dropping the guard undoes it
    jsx! {
        <button ref={node} type="button" className={cx![styles::row, (open.get(), styles::open)]}
            style={style! { "width" => px(40), "--c" => color }} aria-expanded={open.get()}
            onClick={with!((user) move |e: MouseEvent| {
                e.prevent_default();
                open.set(true);
                if let Some(pick) = &on_pick { pick.call(user.clone()) }
            })}
            {..rest} data-flx="a.b.row">
            {is_owner.then(|| jsx! { <CrownIcon size={16} /> })}
            {items.iter().map(|item| jsx! { <Item key={item.id} item={item} /> }).collect::<Vec<_>>()}
            {children}
        </button>
    }
}
```

- Text stands in quotes: `<b>"Hello " {name}</b>`. Elements and attributes keep
  React's or HTML's names, both work (`className`/`class`, `tabIndex`, `strokeWidth`).
  Props of components are written `isOwner` or `is_owner`.
- Every component follows every store value it reads while rendering, like
  `observer`. `State`, `Ref` and handles are `Copy`; other values are cloned
  into closures with `with!((a, b) move |...| ...)`.
- Closure arguments need their type: `|e: MouseEvent|`. `e.current_target()`,
  `e.stop_propagation()`, `e.value()`, `e.checked()` are React's; the rest is the browser's own event.
- `useState(x)` -> `use_state(|| x)`; `setX(v)` -> `x.set(v)`; `setX(p => ...)` -> `x.update(|p| ...)`.
  `x.get()` is always the newest value, also in an old closure. React closures see the value of their
  render; where the source depends on that, read it into a `let` first.
- `useMemo/useCallback/useEffect/useLayoutEffect/useInsertionEffect(f, deps)` -> `use_...(deps, f)`. No deps: `Always`. `[]`: `()`.
  An effect answers `()`, a closure, or a guard (`Listener`, `Timer`, `Frame`, `ResizeWatch`, `rx::Disposer`).
- Something worked out of large stores: `use_computed(deps, || ...)`; renders again only when the result differs.
- `createContext` -> `static X: Context<T> = Context::new(|| default)`, `X.provide(value, children)`, `use_context(&X)`.
- `createPortal(x, el)` -> `portal(x, &el)`. `cloneElement(child, p)` -> `child.with_attrs(Attrs::new().set(..).on("click", ..).refer(node))`.
  Own handler and the child's: `child.attrs().handler("click")` and call it with `e.fired()`.
- `forwardRef`: take `#[rest] rest: Attrs` and spread it; `ref={}` travels in it.
- A component with `#[rest]` can be given any usual attribute or handler (`<Button id="save" onMouseEnter={..}>`)
  without naming it; they arrive in `rest`. To put your own handler in its place: `let on_click = rest.take_handler("click")`,
  then `on_click.call(e.fired())`, or `Handler::both(on_click, mine)`. Better than a prop `on_click: Callback<MouseEvent>`,
  as it takes `|| ...`, `|e: MouseEvent| ...`, `Callback` and `Option` alike.
- `dangerouslySetInnerHTML={{__html: x}}` -> `dangerouslySetInnerHTML={x}`.
- `window.addEventListener` in an effect -> `Listener::new(&dom::window(), "keydown", |e: web::KeyboardEvent| ...)`.
- `await` in handlers: `view::spawn(async move { ... })`.
- `x && <A/>` -> `{x.then(|| jsx!(<A/>))}`; `x ? a : b` -> `{if x { jsx!(..) } else { jsx!(..) }}`.
  A place that is sometimes empty still counts, as in React: do not leave the `{...}` out.
- `motion.div`, `AnimatePresence` -> `ui::motion`. Icons -> `icons::CrownIcon`; as a value (`icon={CrownIcon}`) `CrownIcon::ICON`,
  drawn with `<Icon icon={icon} />`. Pictures and sounds: `css::files::SOUNDS_MESSAGE_MP3`.
- `i18n._(msg)`/`t`: the window is English only, so the English text stands in the code:
  `tr!("Community owner")`, `tr!("{count, plural, one {# member} other {# members}}", count = n)`.

## Forms

`react-hook-form` is `ui::components::form::use_form`; the values are a struct, a field of it is `field!(name)`.

```rust
#[derive(Clone, PartialEq, Default)]
struct Inputs { name: String, is_open: bool }

let form = use_form(|| Inputs { name: guild.name.clone(), is_open: false });       // useForm({defaultValues}); `Copy`
let is_open = form.control(field!(is_open), Rules::new());                          // <Controller name="isOpen">
let submit = move |values: Inputs| work(async move {
    if let Err(error) = save(values).await {
        form.set_error("name", FieldError::server(error.message));                  // setError('name', {type: 'server', message})
    }
});
jsx! {
    <Form onSubmit={form.submit(submit)} aria-label={tr!("Edit")}>                  // <Form form={form} onSubmit={submit}>
        <Input {..form.register(field!(name), Rules::new().required(tr!("Name it")).max_length(100, tr!("Too long")))}
            label={tr!("Name")} error={form.error("name")} />
        <Switch label={tr!("Open")} value={is_open.value} onChange={is_open.on_change} />
    </Form>
    <Button submitting={form.is_submitting()} disabled={!form.is_dirty()}           // formState.isSubmitting, isDirty
        onClick={move || view::spawn(form.handle_submit(Callback::new(submit)))}>...</Button>
}
```

`watch` -> `form.watch(field!(name))`; `getValues` -> `form.values()`; `setValue(.., {shouldDirty: true})` ->
`form.set_value(field!(name), text, SetValue::DIRTY)`; `reset(values)` -> `form.reset(values)`; `reset()` ->
`form.reset_to_defaults()`. `useRemoteFormReset` -> `use_remote_form_reset`. `register` is for text, `control` for the rest.
A prop that is an async function is `Callback<A, Work>`, given as `|a| work(async move { ... })`.
## Menus

- A menu that is JSX in the source is `<MenuGroup>`, `<MenuItem>`, `<SubMenu>` ... of `ui::action_menu`, with the same props.
  It is opened with `ui::commands::context_menu_commands`: `open_from_event(&e, move || jsx!(<GuildMenu guild={&guild} />), Default::default())`;
  `move |on_close: Callback| ...` where an item closes it itself.
- A menu that is data (`*MenuData.tsx`, `MenuGroupType`) is `MenuData`, a list of groups. `menu_group!` takes entries,
  `Option`s and lists of them, so `cond && {...}` is `cond.then(|| ...)`:

```rust
pub fn channel_menu(channel: &Rc<Channel>, muted: bool) -> MenuData {
    vec![
        menu_group![
            MenuEntry::action(tr!("Edit channel"), with!((channel) move || edit(&channel))).icon(jsx!(<EditIcon size={20} />)),
            can_pin(channel).then(|| MenuEntry::action(tr!("Pin"), pin).hint(tr!("For everyone"))),
            MenuEntry::submenu(tr!("Notifications"), menu_group![
                MenuEntry::radio(tr!("All messages"), !muted, || set_muted(false)),
                MenuEntry::radio(tr!("Nothing"), muted, || set_muted(true)),
            ]),
            MenuEntry::checkbox(tr!("Hide names"), hidden, move |on| hide(on)),
            MenuEntry::slider(tr!("Volume"), volume, 0.0..=200.0, set_volume).step(5.0),
        ],
        menu_group![MenuEntry::action(tr!("Delete"), delete).icon(jsx!(<DeleteIcon size={20} />)).danger()],
    ]
}
// jsx! { <DataMenuRenderer groups={channel_menu(&channel, muted)} excludeLabels={vec![tr!("Pin")]} /> }
```

- The label for typing to an item is the text among its children. A component has none there: use `MenuItemPrimitive` with a `label` then.

## Stores

```rust
rx::store!(pub fn guilds() -> Guilds = Guilds::default(););

#[derive(Default)]
pub struct Guilds { all: ObsMap<Id, Rc<Guild>>, }

impl Guilds {
    pub fn get(&self, id: Id) -> Option<Rc<Guild>> { self.all.get(&id) }
}
```

- `guilds().get(id)` anywhere; `&'static`, so closures may keep it. `computed` getters: a field `Computed<T>`.
- Records are `Rc<Record>`, changed by making a new one (`Rc::new(Guild { name, ..(*old).clone() })`).
- Ids are `base::Id`: `Copy`, a number; `Id::ME`, `Id::FAVORITES` for `@me`, `@favorites`, sorted as the source sorts them.
- Several changes together: `rx::batch(|| { ... })`. Handlers, timers and listeners of `view` are batches already.
- Never write to a store inside `with(...)` of the same value: it panics.

## A panic stops the window

`unwrap`, indexing and slicing only where it cannot fail. Text is cut on
`char` boundaries; JavaScript counts UTF-16 units, so lengths that are shown,
limited or sent use `base::text::utf16_len` and friends.

## Is it the same?

A single control: `gallery/run.sh button/` shows the present window's own TypeScript control and the Rust one, each alone,
gives both the same clicks and keys and compares elements, focus, callbacks and pixels after each, in about three seconds
(`--rust` builds only the Rust side, `--show` shows more lines, `--pictures <folder>` keeps the pictures). A scene is written
twice under one name, in `gallery/original/scenes/<area>.tsx` and `crates/gallery/src/<area>.rs`; what to do with it stands in
`gallery/steps/<area>.mjs`. Anything of the source that works without a server can be shown there. Whole screens:

`scripts/compare.sh <area>/[<screen>]` drives the Rust window through the
screens of `compare/screens.js` and compares it with the saved reference of the
present window. A part is done when its screens say 1.0000 (or the reason why
not is written in `docs/STATUS.md`) and the pictures agree.

Before you commit: `cargo check --target wasm32-unknown-unknown` without
warnings, `cargo test` for the crates without a browser, `scripts/test-view.sh` if `view` changed.
