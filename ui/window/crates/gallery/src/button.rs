// SPDX-License-Identifier: AGPL-3.0-or-later

use crate::{log, Scene};
use icons::{PlusIcon, TrashIcon};
use ui::{Button, ButtonVariant};
use view::prelude::*;

pub const SCENES: &[Scene] = &[("button/variants", variants), ("button/states", states), ("button/clicks", clicks)];

fn variants() -> Node {
    use ButtonVariant::*;
    let all = [Primary, Secondary, Danger, Inverted, InvertedOutline, Ghost];
    jsx! { <>
        {all.map(|v| jsx! { <Button key={format!("{v:?}")} variant={v}>"Save"</Button> }).to_vec()}
        <Button small>"Small"</Button><Button compact>"Compact"</Button><Button superCompact>"Super compact"</Button>
        <Button fitContent>"Fit"</Button><Button fitContainer>"Wide"</Button><Button matchSkeletonHeight>"Tall"</Button>
    </> }
}

fn states() -> Node {
    jsx! { <>
        <Button disabled>"Off"</Button><Button submitting>"Busy"</Button><Button recording>"Recording"</Button>
        <Button square aria-label="Add" icon={jsx!(<PlusIcon size={18} />)} />
        <Button leftIcon={jsx!(<PlusIcon size={18} />)} rightIcon={jsx!(<TrashIcon size={18} weight="bold" />)} className="mine" contentClassName="inner" data-flx="own" type="submit">"Both"</Button>
    </> }
}

fn clicks() -> Node {
    let n = use_state(|| 0);
    jsx! { <>
        <Button id="a" onClick={move |_: MouseEvent| { log("click"); n.update(|n| *n += 1) }} onKeyDown={|e: KeyboardEvent| log(format!("key {}", e.key()))}>"Clicked " {n.get()}</Button>
        <Button id="b" disabled onClick={|| log("off")}>"Off"</Button>
        <Button id="c" submitting={n.get() > 2} onClick={move || { log("busy"); n.update(|n| *n += 1) }}>"Busy later"</Button>
    </> }
}
