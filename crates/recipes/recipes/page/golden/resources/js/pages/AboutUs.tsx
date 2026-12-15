// The `AboutUs` page. This page is the app's: `ignibyte make:page` wrote it once.

import { Card, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import AppLayout from '@/layouts/app-layout';

export default function AboutUs() {
    return (
        <AppLayout title="About us">
            <Card>
                <CardHeader>
                    <CardTitle>About us</CardTitle>
                    <CardDescription>Nothing is here yet.</CardDescription>
                </CardHeader>
            </Card>
        </AppLayout>
    );
}
