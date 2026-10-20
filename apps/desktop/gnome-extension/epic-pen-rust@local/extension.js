import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Meta from 'gi://Meta';
import { Extension } from 'resource:///org/gnome/shell/extensions/extension.js';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

const PATH = '/org/gnome/Shell/Extensions/EpicPenRust';
const IFACE = 'org.gnome.Shell.Extensions.EpicPenRust1';
const XML = `<node><interface name="${IFACE}">
  <method name="Open"><arg type="s" direction="in"/><arg type="s" direction="out"/></method>
  <method name="Register"><arg type="s" direction="in"/></method>
  <method name="Configure"><arg type="b" direction="in"/></method>
  <signal name="Changed"><arg type="s"/></signal>
  <signal name="Cursor"><arg type="d"/><arg type="d"/></signal>
  <signal name="Toolbar"><arg type="s"/></signal>
  <signal name="Closed"/>

  <method name="Close"/>
  <method name="Status"><arg type="s" direction="out"/></method>
</interface></node>`;

function fail(invocation, error) {
  invocation.return_dbus_error(`${IFACE}.Error`, String(error.message ?? error));
}

function returnJson(invocation, value) {
  invocation.return_value(new GLib.Variant('(s)', [JSON.stringify(value)]));
}

export default class EpicPenWayland extends Extension {
  enable() {
    this._client = null;
    this._layoutSource = 0;
    this._sources = new Set();
    this._windows = new Map();
    this._policies = new Map();
    this._tracked = new Map();
    this._watched = new Map();
    this._cursorSource = 0;
    this._refreshPicking = false;
    this._layoutPasses = 0;
    this._signals = [];
    this._dbus = Gio.DBusExportedObject.wrapJSObject(XML, this);
    this._dbus.export(Gio.DBus.session, PATH);
    this._signals.push([global.display, global.display.connect('window-created', (_display, window) => {
      if (this._client) this._watchWindow(window);
      this._queueLayout();
    })]);
    this._signals.push([global.display, global.display.connect('notify::focus-window', () => this._queueLayout())]);
    this._signals.push([Main.layoutManager, Main.layoutManager.connect('monitors-changed', () => {
      this._queueLayout();
      this._changed();
    })]);

  }

  disable() {
    this._release();
    for (const [object, id] of this._signals)
      object.disconnect(id);
    this._signals = [];
    for (const source of this._sources)
      GLib.Source.remove(source);
    this._sources.clear();
    this._layoutSource = 0;
    this._dbus.unexport();
    this._dbus = null;
  }

  _authorized(invocation) {
    if (!this._client || invocation.get_sender() !== this._client.sender)
      throw new Error('This connection does not own the Velx session.');
    return this._client;
  }

  _monitors() {
    const identities = new Map(global.backend.get_monitor_manager().get_logical_monitors()
      .map(m => [m.get_number(), m.get_monitors().map(p =>
        [p.get_connector(), p.get_vendor(), p.get_product(), p.get_serial()].join(':'))
        .sort().join('|')]));
    return Main.layoutManager.monitors.map(m => ({
      id: m.index,
      key: identities.get(m.index) ?? `monitor-${m.index}`,
      primary: m.index === Main.layoutManager.primaryIndex,
      x: m.x, y: m.y, width: m.width, height: m.height,
      scale: m.geometry_scale,
    }));
  }

  _snapshot() {
    const [x, y] = global.get_pointer();
    return {
      version: 6,
      monitors: this._monitors(),
      cursor: { x, y },
    };
  }

  _describeWindows() {
    if (!this._client)
      return [];
    return [...this._tracked.entries()].flatMap(([token, window]) => {
      const policy = this._policyForWindow(window);
      if (!policy || !window.get_compositor_private()?.mapped) return [];
      const r = window.get_frame_rect();
      return [{
        token, role: policy.role, native: true, x: r.x, y: r.y,
        width: r.width, height: r.height, above: window.is_above(), focused: window.has_focus()
      }];
    });
  }

  _policyForWindow(window) {
    if (!this._client || window.get_client_type() !== Meta.WindowClientType.WAYLAND ||
      window.get_pid() !== this._client.pid)
      return null;
    return this._policies.get(window.get_title()) ?? null;
  }

  OpenAsync([json], invocation) {
    try {
      if (this._client)
        throw new Error('Another Velx session is already attached.');
      if (json.length > 16384)
        throw new Error('Shortcut request is too large.');
      const request = JSON.parse(json);
      if (request.version !== 6)
        throw new Error('Unsupported bridge protocol.');
      const sender = invocation.get_sender();
      const [pid] = Gio.DBus.session.call_sync('org.freedesktop.DBus', '/org/freedesktop/DBus',
        'org.freedesktop.DBus', 'GetConnectionUnixProcessID', new GLib.Variant('(s)', [sender]),
        new GLib.VariantType('(u)'), Gio.DBusCallFlags.NONE, 1000, null).deep_unpack();
      this._client = { sender, pid, watcher: 0 };
      this._policies.clear();
      this._tracked.clear();
      this._client.watcher = Gio.bus_watch_name_on_connection(Gio.DBus.session, sender,
        Gio.BusNameWatcherFlags.NONE, null, () => this._release());
      this._queueLayout(true);
      returnJson(invocation, this._snapshot());
    } catch (error) {
      if (this._client?.sender === invocation.get_sender())
        this._release();
      fail(invocation, error);
    }
  }

  _emit(name, parameters) {
    if (this._client)
      Gio.DBus.session.emit_signal(this._client.sender, PATH, IFACE, name, parameters);
  }

  RegisterAsync([json], invocation) {
    try {
      this._authorized(invocation);
      if (json.length > 4096) throw new Error('Window policy is too large.');
      const policy = JSON.parse(json);
      if (typeof policy.token !== 'string' || policy.token.length < 16 || policy.token.length > 128 ||
        !['toolbar', 'monitor_overlay', 'panel'].includes(policy.role) ||
        !['primary_toolbar', 'monitor_bounds', 'toolbar_adjacent'].includes(policy.placement) ||
        !['above', 'normal'].includes(policy.stacking) || !['all', 'current'].includes(policy.workspace) ||
        !['hidden', 'visible'].includes(policy.tasklist) ||
        (policy.monitor !== null && policy.monitor !== undefined && !Number.isInteger(policy.monitor)) ||
        (policy.anchor !== null && policy.anchor !== undefined && typeof policy.anchor !== 'string') ||
        (policy.offset_y !== null && policy.offset_y !== undefined && !Number.isInteger(policy.offset_y)))
        throw new Error('Invalid window policy.');
      if ((policy.role === 'toolbar' && policy.placement !== 'primary_toolbar') ||
        (policy.role === 'monitor_overlay' && policy.placement !== 'monitor_bounds') ||
        (policy.role === 'panel' && (policy.placement !== 'toolbar_adjacent' || !policy.anchor)) ||
        this._policies.has(policy.token))
        throw new Error('Window role and placement do not match.');
      this._policies.set(policy.token, policy);
      for (const window of this._watched.keys()) {
        const matched = this._adoptWindow(window);
        if (matched?.role === 'toolbar') this._publishToolbarBounds(window, matched);
      }
      this._queueLayout();
      invocation.return_value(null);
    } catch (error) { fail(invocation, error); }
  }

  _changed() {
    if (this._client)
      this._emit('Changed', new GLib.Variant('(s)', [JSON.stringify(this._snapshot())]));
  }

  ConfigureAsync([cursor], invocation) {
    try {
      this._authorized(invocation);
      if (cursor && !this._cursorSource) {
        let previous = '';
        this._cursorSource = GLib.timeout_add(GLib.PRIORITY_DEFAULT, 16, () => {
          const [x, y] = global.get_pointer();
          const position = `${x},${y}`;
          if (position !== previous) {
            previous = position;
            this._emit('Cursor', new GLib.Variant('(dd)', [x, y]));
          }
          return GLib.SOURCE_CONTINUE;
        });
      } else if (!cursor && this._cursorSource) {
        GLib.Source.remove(this._cursorSource);
        this._cursorSource = 0;
      }
      this._queueLayout(true);
      const source = GLib.timeout_add(GLib.PRIORITY_DEFAULT, 50, () => {
        this._sources.delete(source);
        this._queueLayout(true);
        return GLib.SOURCE_REMOVE;
      });
      this._sources.add(source);
      invocation.return_value(null);
    } catch (error) {
      fail(invocation, error);
    }
  }

  _watchWindow(window) {
    if (!this._client || window.get_client_type() !== Meta.WindowClientType.WAYLAND ||
      window.get_pid() !== this._client.pid || this._watched.has(window))
      return;
    const signals = [];
    const watch = (object, name) => {
      if (object) signals.push([object, object.connect(name, () => {
        const policy = this._adoptWindow(window);
        if (policy?.role === 'toolbar' &&
          (name === 'position-changed' || name === 'size-changed')) this._publishToolbarBounds(window, policy);
        this._queueLayout();
      })]);
    };
    watch(window, 'notify::title');
    watch(window, 'position-changed');
    watch(window, 'size-changed');
    watch(window.get_compositor_private(), 'notify::mapped');
    signals.push([window, window.connect('unmanaged', () => {
      for (const [object, id] of signals) object.disconnect(id);
      this._watched.delete(window);
      const token = this._policyForWindow(window)?.token;
      if (token) { this._tracked.delete(token); this._policies.delete(token); }
      this._windows.delete(window);
      this._queueLayout();
    })]);
    this._watched.set(window, signals);
    const policy = this._adoptWindow(window);
    if (policy?.role === 'toolbar') this._publishToolbarBounds(window, policy);
    this._queueLayout();
  }

  _adoptWindow(window) {
    const policy = this._policyForWindow(window);
    if (policy) this._tracked.set(policy.token, window);
    return policy;
  }

  _restoreWindow(window, previous, role) {
    if (role === 'toolbar') {
      window.set_type(previous.type);
      window.make_above();
      window.raise();
    } else {
      // The client destroys these surfaces after it receives Closed. Mutter
      // does not support minimizing this class of non-minimizable Wayland window.
      if (!previous.above) window.unmake_above();
      if (!previous.sticky) window.unstick();
    }
    window.show_in_window_list();
    this._windows.delete(window);
  }

  _publishToolbarBounds(window, policy) {
    if (!this._client || this._policyForWindow(window) !== policy)
      return;
    const r = window.get_frame_rect();
    this._emit('Toolbar', new GLib.Variant('(s)', [JSON.stringify({
      token: policy.token, x: r.x, y: r.y, width: r.width, height: r.height,
    })]));
  }

  StatusAsync(_params, invocation) {
    try {
      returnJson(invocation, {
        version: 6, connected: this._client !== null,
        layoutPasses: this._layoutPasses, cursorTracking: this._cursorSource !== 0,
        monitors: this._monitors(), windows: this._describeWindows(),
      });
    } catch (error) {
      fail(invocation, error);
    }
  }

  CloseAsync(_params, invocation) {
    try {
      this._authorized(invocation);
      this._release();
      invocation.return_value(null);
    } catch (error) {
      fail(invocation, error);
    }
  }

  _queueLayout(refreshPicking = false) {
    this._refreshPicking ||= refreshPicking;
    if (this._layoutSource || !this._client)
      return;
    this._layoutSource = GLib.idle_add(GLib.PRIORITY_DEFAULT_IDLE, () => {
      this._sources.delete(this._layoutSource);
      this._layoutSource = 0;
      if (this._client)
        this._layout(this._refreshPicking);
      this._refreshPicking = false;
      return GLib.SOURCE_REMOVE;
    });
    this._sources.add(this._layoutSource);
  }

  _layout(refreshPicking) {
    if (!this._client)
      return;
    this._layoutPasses++;
    let toolbar = null;
    const panels = [];
    for (const window of this._tracked.values()) {
      const policy = this._policyForWindow(window);
      if (!policy) continue;
      if (!window.get_compositor_private()?.mapped)
        continue;
      let entry = this._windows.get(window);
      if (!entry) {
        entry = { above: window.is_above(), sticky: window.is_on_all_workspaces(), type: window.get_window_type(), role: policy.role, positioned: false };
        this._windows.set(window, entry);
      }
      // A Wayland toplevel is otherwise NORMAL even with is_resizable=false in
      // GPUI. UTILITY keeps native dragging but disables Mutter tiling/maximizing.
      if (policy.role === 'toolbar' && window.get_window_type() !== Meta.WindowType.UTILITY)
        window.set_type(Meta.WindowType.UTILITY);
      if (policy.workspace === 'all' && !window.is_on_all_workspaces()) window.stick();
      if (policy.workspace === 'current' && window.is_on_all_workspaces()) window.unstick();
      if (policy.stacking === 'above' && !window.is_above()) window.make_above();
      if (policy.stacking === 'normal' && window.is_above()) window.unmake_above();
      if (policy.tasklist === 'hidden') window.hide_from_window_list();
      if (policy.tasklist === 'visible') window.show_in_window_list();
      // Mutter 50 caches pointer picking across wl_surface input-region changes.
      // Invalidate allocation/picking for our actors so cursor/ink and Ghost transitions
      // take effect even when their geometry and transparent pixels stay identical.
      if (refreshPicking)
        window.get_compositor_private().queue_relayout();
      if (policy.role === 'toolbar') {
        toolbar = window;
        if (policy.placement === 'primary_toolbar' && !entry.positioned && Main.layoutManager.primaryMonitor) {
          const m = Main.layoutManager.primaryMonitor;
          const r = window.get_frame_rect();
          if (r.x !== m.x + 24 || r.y !== m.y + 48)
            window.move_frame(false, m.x + 24, m.y + 48);
          entry.positioned = true;
        }
        continue;
      }
      if (policy.placement === 'toolbar_adjacent') {
        panels.push([window, policy]);
        continue;
      }
      const monitor = Main.layoutManager.monitors.find(m => m.index === policy.monitor);
      if (!monitor)
        continue;
      const r = window.get_frame_rect();
      if (r.x !== monitor.x || r.y !== monitor.y || r.width !== monitor.width || r.height !== monitor.height)
        window.move_resize_frame(true, monitor.x, monitor.y, monitor.width, monitor.height);
    }
    if (toolbar) {
      for (const [panel, policy] of panels) {
        const anchor = this._tracked.get(policy.anchor);
        if (!anchor) continue;
        const anchorBounds = anchor.get_frame_rect();
        const r = panel.get_frame_rect();
        const monitor = Main.layoutManager.monitors.find(m => m.index === policy.monitor);
        if (!monitor) continue;
        const right = anchorBounds.x + anchorBounds.width + 4;
        const x = Math.max(monitor.x, right + r.width <= monitor.x + monitor.width ? right : anchorBounds.x - r.width - 4);
        const y = Math.max(monitor.y, Math.min(anchorBounds.y + (policy.offset_y ?? 0), monitor.y + monitor.height - r.height));
        if (r.x !== x || r.y !== y)
          panel.move_frame(true, x, y);
      }
    }
    for (const role of ['monitor_overlay', 'panel', 'toolbar'])
      for (const [window] of this._windows)
        if (this._policyForWindow(window)?.role === role) window.raise();
  }

  _release() {
    if (!this._client)
      return;
    const client = this._client;
    this._emit('Closed', null);
    this._client = null;
    if (this._cursorSource) {
      GLib.Source.remove(this._cursorSource);
      this._cursorSource = 0;
    }
    for (const signals of this._watched.values())
      for (const [object, id] of signals) object.disconnect(id);
    this._watched.clear();
    if (client.watcher)
      Gio.bus_unwatch_name(client.watcher);
    for (const [window, previous] of this._windows)
      this._restoreWindow(window, previous, this._policies.get(window.get_title())?.role);
    this._windows.clear();
    this._policies.clear();
    this._tracked.clear();
  }
}
