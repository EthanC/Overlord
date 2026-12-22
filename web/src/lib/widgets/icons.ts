// The icons a widget can use instead of its default one (`widgets.icon`).
// Each icon is imported by path so only this set is bundled.

import Activity from '@lucide/svelte/icons/activity';
import AtSign from '@lucide/svelte/icons/at-sign';
import Bell from '@lucide/svelte/icons/bell';
import BookOpen from '@lucide/svelte/icons/book-open';
import Bookmark from '@lucide/svelte/icons/bookmark';
import Briefcase from '@lucide/svelte/icons/briefcase';
import Bug from '@lucide/svelte/icons/bug';
import Calendar from '@lucide/svelte/icons/calendar';
import Camera from '@lucide/svelte/icons/camera';
import Car from '@lucide/svelte/icons/car';
import Cat from '@lucide/svelte/icons/cat';
import ChartColumn from '@lucide/svelte/icons/chart-column';
import ChartLine from '@lucide/svelte/icons/chart-line';
import ChartPie from '@lucide/svelte/icons/chart-pie';
import Clock from '@lucide/svelte/icons/clock';
import Cloud from '@lucide/svelte/icons/cloud';
import CloudSun from '@lucide/svelte/icons/cloud-sun';
import Code from '@lucide/svelte/icons/code';
import Coffee from '@lucide/svelte/icons/coffee';
import Cpu from '@lucide/svelte/icons/cpu';
import Database from '@lucide/svelte/icons/database';
import Dog from '@lucide/svelte/icons/dog';
import DollarSign from '@lucide/svelte/icons/dollar-sign';
import Eye from '@lucide/svelte/icons/eye';
import Film from '@lucide/svelte/icons/film';
import Flag from '@lucide/svelte/icons/flag';
import Flame from '@lucide/svelte/icons/flame';
import FlaskConical from '@lucide/svelte/icons/flask-conical';
import Gamepad2 from '@lucide/svelte/icons/gamepad-2';
import Gauge from '@lucide/svelte/icons/gauge';
import GitBranch from '@lucide/svelte/icons/git-branch';
import Globe from '@lucide/svelte/icons/globe';
import GraduationCap from '@lucide/svelte/icons/graduation-cap';
import Hash from '@lucide/svelte/icons/hash';
import Headphones from '@lucide/svelte/icons/headphones';
import Heart from '@lucide/svelte/icons/heart';
import House from '@lucide/svelte/icons/house';
import Image from '@lucide/svelte/icons/image';
import Inbox from '@lucide/svelte/icons/inbox';
import Key from '@lucide/svelte/icons/key';
import LayoutDashboard from '@lucide/svelte/icons/layout-dashboard';
import Leaf from '@lucide/svelte/icons/leaf';
import Lightbulb from '@lucide/svelte/icons/lightbulb';
import Link from '@lucide/svelte/icons/link';
import List from '@lucide/svelte/icons/list';
import ListTodo from '@lucide/svelte/icons/list-todo';
import Lock from '@lucide/svelte/icons/lock';
import Mail from '@lucide/svelte/icons/mail';
import MapPin from '@lucide/svelte/icons/map-pin';
import Megaphone from '@lucide/svelte/icons/megaphone';
import MessageSquare from '@lucide/svelte/icons/message-square';
import Mic from '@lucide/svelte/icons/mic';
import Moon from '@lucide/svelte/icons/moon';
import Newspaper from '@lucide/svelte/icons/newspaper';
import NotebookPen from '@lucide/svelte/icons/notebook-pen';
import Package from '@lucide/svelte/icons/package';
import Pin from '@lucide/svelte/icons/pin';
import Plane from '@lucide/svelte/icons/plane';
import Puzzle from '@lucide/svelte/icons/puzzle';
import Radio from '@lucide/svelte/icons/radio';
import Rocket from '@lucide/svelte/icons/rocket';
import Rss from '@lucide/svelte/icons/rss';
import Satellite from '@lucide/svelte/icons/satellite';
import Search from '@lucide/svelte/icons/search';
import Server from '@lucide/svelte/icons/server';
import Shield from '@lucide/svelte/icons/shield';
import ShoppingCart from '@lucide/svelte/icons/shopping-cart';
import Sparkles from '@lucide/svelte/icons/sparkles';
import Star from '@lucide/svelte/icons/star';
import Sun from '@lucide/svelte/icons/sun';
import Terminal from '@lucide/svelte/icons/terminal';
import Thermometer from '@lucide/svelte/icons/thermometer';
import TrainFront from '@lucide/svelte/icons/train-front';
import TrendingUp from '@lucide/svelte/icons/trending-up';
import Trophy from '@lucide/svelte/icons/trophy';
import Tv from '@lucide/svelte/icons/tv';
import User from '@lucide/svelte/icons/user';
import Users from '@lucide/svelte/icons/users';
import Wifi from '@lucide/svelte/icons/wifi';
import Zap from '@lucide/svelte/icons/zap';

import type { IconComponent } from './types';

export interface WidgetIcon {
	/** Stored in `widgets.icon`: the Lucide icon name. */
	name: string;
	icon: IconComponent;
}

export const WIDGET_ICONS: readonly WidgetIcon[] = [
	{ name: 'newspaper', icon: Newspaper },
	{ name: 'rss', icon: Rss },
	{ name: 'globe', icon: Globe },
	{ name: 'bell', icon: Bell },
	{ name: 'inbox', icon: Inbox },
	{ name: 'megaphone', icon: Megaphone },
	{ name: 'mail', icon: Mail },
	{ name: 'message-square', icon: MessageSquare },
	{ name: 'users', icon: Users },
	{ name: 'user', icon: User },
	{ name: 'heart', icon: Heart },
	{ name: 'star', icon: Star },
	{ name: 'sparkles', icon: Sparkles },
	{ name: 'flame', icon: Flame },
	{ name: 'zap', icon: Zap },
	{ name: 'rocket', icon: Rocket },
	{ name: 'trophy', icon: Trophy },
	{ name: 'gamepad-2', icon: Gamepad2 },
	{ name: 'headphones', icon: Headphones },
	{ name: 'mic', icon: Mic },
	{ name: 'film', icon: Film },
	{ name: 'tv', icon: Tv },
	{ name: 'camera', icon: Camera },
	{ name: 'image', icon: Image },
	{ name: 'book-open', icon: BookOpen },
	{ name: 'graduation-cap', icon: GraduationCap },
	{ name: 'briefcase', icon: Briefcase },
	{ name: 'dollar-sign', icon: DollarSign },
	{ name: 'trending-up', icon: TrendingUp },
	{ name: 'chart-line', icon: ChartLine },
	{ name: 'chart-column', icon: ChartColumn },
	{ name: 'chart-pie', icon: ChartPie },
	{ name: 'activity', icon: Activity },
	{ name: 'gauge', icon: Gauge },
	{ name: 'thermometer', icon: Thermometer },
	{ name: 'sun', icon: Sun },
	{ name: 'moon', icon: Moon },
	{ name: 'cloud', icon: Cloud },
	{ name: 'cloud-sun', icon: CloudSun },
	{ name: 'map-pin', icon: MapPin },
	{ name: 'plane', icon: Plane },
	{ name: 'car', icon: Car },
	{ name: 'train-front', icon: TrainFront },
	{ name: 'shopping-cart', icon: ShoppingCart },
	{ name: 'package', icon: Package },
	{ name: 'house', icon: House },
	{ name: 'shield', icon: Shield },
	{ name: 'lock', icon: Lock },
	{ name: 'key', icon: Key },
	{ name: 'bug', icon: Bug },
	{ name: 'code', icon: Code },
	{ name: 'terminal', icon: Terminal },
	{ name: 'cpu', icon: Cpu },
	{ name: 'database', icon: Database },
	{ name: 'server', icon: Server },
	{ name: 'git-branch', icon: GitBranch },
	{ name: 'flask-conical', icon: FlaskConical },
	{ name: 'lightbulb', icon: Lightbulb },
	{ name: 'puzzle', icon: Puzzle },
	{ name: 'layout-dashboard', icon: LayoutDashboard },
	{ name: 'list', icon: List },
	{ name: 'list-todo', icon: ListTodo },
	{ name: 'notebook-pen', icon: NotebookPen },
	{ name: 'pin', icon: Pin },
	{ name: 'flag', icon: Flag },
	{ name: 'bookmark', icon: Bookmark },
	{ name: 'calendar', icon: Calendar },
	{ name: 'clock', icon: Clock },
	{ name: 'hash', icon: Hash },
	{ name: 'at-sign', icon: AtSign },
	{ name: 'link', icon: Link },
	{ name: 'radio', icon: Radio },
	{ name: 'wifi', icon: Wifi },
	{ name: 'satellite', icon: Satellite },
	{ name: 'eye', icon: Eye },
	{ name: 'search', icon: Search },
	{ name: 'coffee', icon: Coffee },
	{ name: 'leaf', icon: Leaf },
	{ name: 'dog', icon: Dog },
	{ name: 'cat', icon: Cat }
];

const byName = new Map(WIDGET_ICONS.map((entry) => [entry.name, entry.icon]));

/** The icon named `name`, or `undefined` when it is empty or not in the set. */
export function widgetIcon(name: string): IconComponent | undefined {
	return byName.get(name);
}

/** Icons whose name contains every word of `query` (case-insensitive). */
export function searchIcons(
	query: string,
	icons: readonly WidgetIcon[] = WIDGET_ICONS
): WidgetIcon[] {
	const words = query
		.toLowerCase()
		.split(/[\s-]+/)
		.filter(Boolean);
	return icons.filter((entry) => words.every((word) => entry.name.includes(word)));
}
