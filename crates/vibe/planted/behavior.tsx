import dayjs from 'dayjs';
import { useState } from 'react';

const Chip = () => <span>chip</span>;

export default function Planted({ rows }) {
    const [open, setOpen] = useState(false);
    console.log(open);
    const chip = Chip;
    return (
        <div>
            <h1>Planted</h1>
            <button onClick={() => setOpen(true)}>Open</button>
            <p style={{ color: 'red' }}>{dayjs().format()}</p>
            <p className={open ? 'text-red-600' : 'text-gray-500'}>It depends.</p>
            <p {...rows}>Spread</p>
            <p title={<b>markup</b>}>An attribute</p>
            <form action="/contact">
                <label>
                    Name
                    <input name="name" />
                </label>
                <textarea name="message" />
                <input type="checkbox" name="copy me" />
            </form>
        </div>
    );
}
