import { isStartupRead } from './fixtures/api-diagnostics'
import { diagnosticScreenshot } from './fixtures/diagnostic-screenshot'
import {test,expect} from './fixtures/test';

test('new player signs up, builds, refreshes and signs back in on mobile',async({page})=>{
 await page.setViewportSize({width:390,height:844});
 await page.goto('/');
 await page.getByRole('navigation',{name:'Get started'}).getByRole('link',{name:'Play free',exact:true}).click();
 await expect(page.getByRole('button',{name:'Create account',exact:true})).toBeVisible();
 await diagnosticScreenshot(page, {path:'target/signup-form-mobile.png',fullPage:true});
 await page.getByLabel('Account',{exact:true}).fill('  NewPlayer  ');
 await page.getByLabel('Password',{exact:true}).fill('simple-password');
 await page.route('*://*/v1/registration?bootstrap=true',async route=>{const response=await route.fetch();const payload=await response.json();expect(response.status()).toBe(201);expect(payload.result.game.status).toBe('ready');payload.result.game={status:'unavailable',code:'Unavailable'};await route.fulfill({response,json:payload})});
 await page.getByRole('button',{name:'Create account',exact:true}).click();
 await expect(page.getByRole('button',{name:'Retry connection'})).toBeVisible();
 await expect(page.getByLabel('Password')).toHaveCount(0);
 expect((await page.request.get('/v1/session')).status()).toBe(200);
 await page.unroute('*://*/v1/registration?bootstrap=true');
 await page.getByRole('button',{name:'Retry connection'}).click();
 const arrival=page.getByRole('main',{name:'Arrival'});
 await expect(arrival).toBeVisible();
 await arrival.getByRole('button',{name:'Skip intro'}).click();
 await expect(arrival).toBeHidden();
 await expect(page).toHaveURL(/\/briefing$/);
 const session=await(await page.request.get('/v1/session')).json();
 expect(session.memberships).toHaveLength(1);
 await page.getByRole('link',{name:'Develop',exact:true}).click();
 const upgrade = page.getByRole('link',{name:'Upgrade Metal Mine',exact:true});
 await upgrade.click();
 const confirm = page.getByRole('button',{name:'Confirm upgrade',exact:true});
 await expect(confirm).toBeEnabled();
 await confirm.click();
 const active = page.getByRole('region',{name:'Active construction',exact:true});
 const construction = active.getByRole('heading',{name:'Upgrading Metal Mine to level 1',exact:true});
 await expect(construction).toBeVisible();
 // The same heading appears for an optimistic order. Reload after the server's
 // confirmed construction replaces its estimated finish.
 const remaining = active.getByRole('term').filter({hasText:/^Time remaining$/});
 await expect(remaining).toBeVisible();
 const startupReads:string[]=[];
 page.on('request',r=>{const url = new URL(r.url()); if (isStartupRead(url)) startupReads.push(url.pathname)});
 await page.reload();
 await expect(construction).toBeVisible();
 await expect(remaining).toBeVisible();
 expect(startupReads).toEqual([]);
 await page.getByRole('link',{name:'Menu',exact:true}).click();
 await page.getByRole('main').getByRole('button',{name:'Log out',exact:true}).click();
 await expect(page.getByRole('button',{name:'Sign in',exact:true})).toBeVisible();
 await page.getByRole('link',{name:'Create an account',exact:true}).click();
 await expect(page.getByRole('button',{name:'Create account',exact:true})).toBeVisible();
 await page.getByLabel('Account',{exact:true}).fill('newplayer');
 await page.getByLabel('Password',{exact:true}).fill('different');
 await page.getByRole('button',{name:'Create account',exact:true}).click();
 await expect(page.getByRole('alert')).toContainText('already taken');
 await page.getByRole('link',{name:'Back to sign in',exact:true}).click();
 await expect(page.getByRole('button',{name:'Sign in',exact:true})).toBeVisible();
 await page.getByLabel('Account',{exact:true}).fill('NEWPLAYER');
 await page.getByLabel('Password',{exact:true}).fill('simple-password');
 await page.getByRole('button',{name:'Sign in',exact:true}).click();
 await expect(page.getByRole('heading',{name:/^Empire —/,exact:true})).toBeVisible();
 await expect(page.getByRole('link',{name:'Menu',exact:true})).toBeVisible();
 expect((await(await page.request.get('/v1/session')).json()).account).toBe(session.account);
 await diagnosticScreenshot(page, {path:'target/signup-mobile.png',fullPage:true});
});
