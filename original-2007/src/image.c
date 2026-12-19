/*
SlimeWar an Ataxx Clone
Copyright (C) 2006 Michael Levin

This program is free software; you can redistribute it and/or
modify it under the terms of the GNU General Public License
as published by the Free Software Foundation; either version 2
of the License, or (at your option) any later version.

This program is distributed in the hope that it will be useful,
but WITHOUT ANY WARRANTY; without even the implied warranty of
MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
GNU General Public License for more details.

You should have received a copy of the GNU General Public License
along with this program; if not, write to the Free Software
Foundation, Inc., 51 Franklin Street, Fifth Floor, Boston, MA  02110-1301, USA.
*/
#include "head.h"
#include "stats.h"
#include "board.h"
#include "computer.h"
#include "image.h"
#include "util.h"

#include <allegro.h>
#ifdef C
	#include <stdio.h>
#else
	#include <cstring>
#endif

#define DIRNUM 4
#define FRAMES 7
#define PANNELSIZE 200
#define INFOSIZE 15
static BITMAP *brdpic, *slimepic[4], *walkpic[2][DIRNUM][FRAMES], *tile, *txt, 
       *info, *buf, *rules;
static int imgw, imgh;
extern int is_undomode, nummove, speed_counter, ANIMATE, compy_timer, 
       global_depth, global_eval[2];
static char imgpath[10];

static BITMAP* load_img(int x,int y,char name[]);
static void draw_tile(BITMAP *bmp,int cw,int ch);
static void draw_slime(BITMAP *bmp,BITMAP *slime, int cw, int ch);
static int moveslime(Pos *slime, Pos dest,int turn,int step,BITMAP *buf1,BITMAP *buf2);
static void angry();

Pos getmousepos(){
	return (Pos){mouse_x/imgw,mouse_y/imgh};
}
static int check_file_exist(char path[]){
	FILE *fp = fopen(path,"r");
	if(fp)fclose(fp);
	return (fp != NULL);
}

static BITMAP* load_img(int x,int y,char name[]){
    if(!check_file_exist(name)){
	    if(x == 0)x = (y/2);
		BITMAP *ret = create_bitmap(x,y);
		return ret;
	}
	BITMAP *temp = load_bitmap(name, NULL);
    if(x == 0)
		x = (int)(((double)temp->w/(double)temp->h)*(double)y);
	BITMAP *ret = create_bitmap(x,y);
	stretch_blit(temp,ret,0,0,temp->w,temp->h,0,0,x,y);
	destroy_bitmap(temp);
	return ret;
}

void initpic(){
    imgw = (SCREEN_W - PANNELSIZE) / X; imgh = (SCREEN_H - INFOSIZE) / Y;
	int slimeh = imgh * .8;
	char tmp[20];

	FILE *fp = fopen("image.ini","r");
	if(fp){
        fscanf(fp,"%s",imgpath);
		fclose(fp);
	}else strcpy(imgpath,"frog/");
	

 	if(!check_file_exist("rules.bmp"))rules = create_bitmap(SCREEN_W,SCREEN_H);
	else rules = load_img(SCREEN_W,SCREEN_H,"rules.bmp");


	strcpy(tmp,imgpath);
	strcat(tmp,"tile.bmp");
 	if(!check_file_exist(tmp)){
		tile = create_bitmap(imgw,imgh);
		triangle(tile,tile->w/2,tile->h/2,tile->w,0,0,0,makecol(0,255,0));
		triangle(tile,tile->w/2,0,tile->w,tile->h/2,0,tile->h,makecol(10,200,0));
	}else
    	tile = load_img(imgw,imgh,tmp);

    txt = create_bitmap(PANNELSIZE,SCREEN_H - INFOSIZE);
    info = create_bitmap(SCREEN_W,INFOSIZE);
    brdpic = create_bitmap(SCREEN_W - PANNELSIZE,SCREEN_H - INFOSIZE);
    buf = create_bitmap(SCREEN_W,SCREEN_H);

	int x;
	char path[50] = "";
	for(x = 0; x < 4; ++x){
		strcpy(path,imgpath);
		strcat(path,"slime");
		x += 48; strcat(path,(const char*)&x);x -= 48;
		strcat(path,".bmp");
	 	if(!check_file_exist(path)){
			slimepic[x] = create_bitmap(imgw/2,imgh - imgh/3);
			clear_to_color(slimepic[x],makecol(255,0,255));
			triangle(slimepic[x],0,0,slimepic[x]->w/2,slimepic[x]->h - 10,
				slimepic[x]->w,0,
				makecol(255*(x%2),255*(x > 1),255*((x + 1)%2)));
		}else
			slimepic[x] = load_img(0,slimeh,path);
   }

	int dir,frame,player;
	for(player = 0; player < 2; ++player)
	for(dir = 0; dir < DIRNUM; ++dir)
	for(frame = 0; frame < FRAMES; ++frame){
		strcpy(path,imgpath);
		player += 48; strcat(path,(const char*)&player);player -= 48;
		strcat(path,"/");
		dir += 48; strcat(path,(const char*)&dir);dir -= 48;
		strcat(path,"/");
		frame += 48; strcat(path,(const char*)&frame);frame -= 48;
		strcat(path,".bmp");
		
		if(check_file_exist(path))
	        walkpic[player][dir][frame] = load_img(0,slimeh,path);
		else
			walkpic[player][dir][frame] = slimepic[player + (dir == 2)*2];
	}

}

static void draw_tile(BITMAP *bmp,int cw,int ch){
     blit(tile, bmp, 0,0,cw,ch,cw+imgw,ch+imgh);
}
static void draw_slime(BITMAP *bmp,BITMAP *slime, int cw, int ch){
     draw_sprite(bmp,slime,cw + imgw/2 - slime->w/2,ch + imgh/2 - slime->h/2);
}

void display_tile(Pos sel,int turn){
	int cw,ch;
	cw = sel.x*imgw;
	ch = sel.y*imgh;
	
	draw_tile(brdpic,cw,ch);
    draw_slime(brdpic,slimepic[turn + 1],cw,ch);
	blit(brdpic,screen,0,0,0,0,brdpic->w,brdpic->h);
}
void display(){
     int x,y, cw, ch;

     for(y = 0,ch = 0; y < Y;++y,ch+=imgh){
            for(x = 0,cw = 0; x < X; ++x, cw += imgw){
                 draw_tile(brdpic,cw,ch);
                 if(getbrd((Pos){x,y}) != EMPTY){
					draw_slime(brdpic,slimepic[getbrd((Pos){x,y}) - 1],cw,ch);
                 }
            }
    }
	blit(brdpic,screen,0,0,0,0,brdpic->w,brdpic->h);
}

#define speed 2
static int moveslime(Pos *slime, Pos dest,int turn,int step,BITMAP *buf1,BITMAP *buf2){
	int slimedir;
	if(slime->x > dest.x + speed){
		slime->x -= speed;
		slimedir = 3;
	}else if(slime->x < dest.x - speed){
		slime->x += speed;
		slimedir = 1;
	}if(slime->y > dest.y + speed){
		slime->y -= speed;
		slimedir = 0;
	}else if(slime->y < dest.y - speed){
		slime->y += speed;
		slimedir = 2;
	}

	if(abs(slime->x - dest.x) <= speed && abs(slime->y - dest.y) <= speed){
		draw_slime(buf2,walkpic[turn - 1][slimedir][0],dest.x,dest.y);
		draw_slime(buf1,walkpic[turn - 1][slimedir][0],dest.x,dest.y);
		return 1;
	}
	draw_slime(buf1,walkpic[turn - 1][slimedir]
		[(((step / 4) % (FRAMES - 1)) + 1)],slime->x,slime->y);
	return 0;
}

static int is_animating = 0;
void animate(int turn,int* con,Pos from){
	if(!ANIMATE)return;
	int dir[9],x,num,step,done,phase,slimedir;
	Pos slime[9],place[9],to,pos,start,end,tmp;
	BITMAP *buf1,*buf2;
	num = *con;
	
	to = getbrdcoordinates(getbrdplace());
	for(x = 0; x < 9; ++x){
		slime[x].x = imgw*to.x;
		slime[x].y = imgh*to.y;
		dir[x] = 0;
	}
	for(x = 0; x < num; ++x){
	   	tmp = getbrdcoordinates((int*)*++con);
	    pos.x = (to.x - tmp.x); pos.y = (to.y - tmp.y);
		place[(pos.x + 1) + (pos.y + 1)*3].x = imgw*tmp.x;
		place[(pos.x + 1) + (pos.y + 1)*3].y = imgh*tmp.y;
		dir[(pos.x + 1) + (pos.y + 1)*3] = 1;
	}


	buf1 = create_video_bitmap(brdpic->w,brdpic->h);
	buf2 = create_video_bitmap(brdpic->w,brdpic->h);
	if (!buf1 || !buf2 || is_same_bitmap(buf2,screen) ||
			is_same_bitmap(buf1,screen)|| is_same_bitmap(buf2,buf1)){
    	allegro_message("Unable to display animation\n");
    	ANIMATE = 0;
		return;
	}
	acquire_bitmap(buf1);
	acquire_bitmap(buf2);

	blit(brdpic,buf2,0,0,0,0,buf2->w,buf2->h);
	step = 0,done = 0,phase = 0,slimedir,speed_counter = 0;
	start.x = from.x*imgw,start.y = from.y*imgh,end.x = to.x*imgw,end.y = to.y*imgh;

	draw_tile(buf2,start.x,start.y);
	if(adjcent(to,from))
        draw_slime(buf2,slimepic[turn - 1],start.x,start.y);

	if(ANIMATE == 1){
		draw_slime(buf2,walkpic[turn - 1][2][0],end.x,end.y);
		draw_slime(buf1,walkpic[turn - 1][2][0],end.x,end.y);
		phase = 1;
	}
	is_animating = 1;
	printinfo(turn);
	while (!done) {
	if(speed_counter > 0){
		blit(buf2,buf1,0,0,0,0,buf2->w,buf2->h);
		++step;
		if(phase == 0){
			if(moveslime(&start,end,turn,step,buf1,buf2)){
				blit(buf1,screen,0,0,0,0,buf1->w,buf1->h);
				show_video_bitmap(screen);
				rest(100);
				if(num)
					rest(100);
				phase = 1;
				speed_counter = 0;
			}
		}else{
			done = 1;
			for(x = 0; x < 9; ++x)if(dir[x]){
				done = 0;
				if(moveslime(&slime[x],place[x],turn,step,buf1,buf2)){
                    dir[x] = 0;
					draw_tile(buf2,place[x].x,place[x].y);
					draw_slime(buf2,slimepic[turn - 1],place[x].x,place[x].y);
	
				}
			}
		}
		blit(buf1,screen,0,0,0,0,buf1->w,buf1->h);
		show_video_bitmap(screen);
		--speed_counter;
    }else
		rest(5);
	}
	rest(100);
	release_bitmap(buf2);
	release_bitmap(buf1);
	destroy_bitmap(buf2);
	destroy_bitmap(buf1);
	is_animating = 0;
	printinfo(turn);
}

static char *slimename[2] = {"Crono","Magus"},playername[2][20] = {"a","b"};

void setnames(char *p1,char *p2){
	if(p1)strcpy(playername[0],p1);
	if(p2)strcpy(playername[1],p2);
}
void printwhowon(){
	int won,h,is_tie;
	char a[80],tofile[120];

	rectfill(txt,0,(int)(SCREEN_H*(.4)),txt->w,(int)(SCREEN_H*(.6)),0);

	won = (getnumslimes(1) > getnumslimes(2)) ? 1 : 2,h = SCREEN_H/2;
	strcpy(a,"");
	
	textprintf_ex(txt,font,0,h,makecol(255, 255, 255),-1,
		" Game Over ");

	--nummove;
	if(is_draw()){
		strcpy(a," Draw by Repetition! ");
		++nummove;
		is_tie = 2;
	}else if(getnumslimes(1) != getnumslimes(2)){
        is_tie = 0;
		strcat(a," ");
		strcat(a,slimename[won - 1]);
		strcat(a," ");
		strcat(a,playername[won - 1]);
		strcat(a," Won ");
	}else{
		strcat(a," Tie! ");
		is_tie = 1;
	}
	textprintf_ex(txt,font,0,h += text_height(font)+5,makecol(255, 255, 255),-1,
		a);

	textprintf_ex(txt,font,0,h += text_height(font)+5,makecol(255, 255, 255),-1,
		" %d vs %d ",getnumslimes(won),getnumslimes(nextturn(won)));

 
	textprintf_ex(txt,font,0,h += text_height(font)+5,makecol(255, 255, 255),-1,
		" In %d Turns ",nummove);

	blit(txt,screen,0,0,brdpic->w,0,SCREEN_W,SCREEN_H);
		
		
	FILE *fp = fopen("wonlog.txt","a");
	strcpy(tofile,"Date %d");
	strcat(tofile,slimename[won - 1]);
	strcat(tofile,playername[won - 1]);
	if(is_tie == 1)	strcat(tofile," Tied ");
	if(is_tie == 2)	strcat(tofile," Drew by Repetition! ");
	if(is_tie == 0)	strcat(tofile," beat ");

	strcat(tofile,slimename[nextturn(won) - 1]);
	strcat(tofile,playername[nextturn(won) - 1]);
	strcat(tofile,
		" Time %d.%d vs %d.%d Slimes %d vs %d Turns %d depth %d vs %d \n");
		
	 fprintf(fp,tofile,time(0),
		gettime(won)/100,gettime(won)%100,
		gettime(nextturn(won))/100,gettime(nextturn(won))%100,
		getnumslimes(won),getnumslimes(nextturn(won)),nummove,
 		getdepth(won),getdepth(nextturn(won)));
	fclose(fp);

	to_file(tofile,time(0),
		gettime(won)/100,gettime(won)%100,
		gettime(nextturn(won))/100,gettime(nextturn(won))%100,
		getnumslimes(won),getnumslimes(nextturn(won)),nummove,
 		getdepth(won),getdepth(nextturn(won)));
}

void printname(int turn){
	int x,h;
	char temp[100];
	clear_to_color (txt, 1);
	strcpy(temp," ");
	strcat(temp,slimename[turn - 1]);
	strcat(temp,"'s Turn");
	textprintf_ex(txt, font,0,txt->h/2,makecol(255, 255, 255),-1,temp);
		
	for(x = 0,h = 5;x < 2; ++x,h = txt->h - 9*(text_height(font)+ 5)){
		strcpy(temp,playername[x]);
		strcat(temp," ");
		strcat(temp,slimename[x]);
		textprintf_ex(txt,font,5,h,makecol(255, 255, 255),-1,temp);
		textprintf_ex(txt, font,5,h += text_height(font)+5,makecol(255, 255, 255),-1,
		 	"has %d slimes",getnumslimes(x+1));
		textprintf_ex(txt, font,5,h += text_height(font)+5,makecol(255, 255, 255),-1,
		 	"Time %d.%2.2d",gettime(x+1)/100,gettime(x+1)%100);
		textprintf_ex(txt, font,5,h += text_height(font)+5,makecol(255, 255, 255),-1,
		 	"turn %d",nummove);

		if(gettype(x) != COMPUTER) continue;

		textprintf_ex(txt,font,5,h += text_height(font)+5,makecol(255, 255, 255),-1,
			"depth %d",getdepth(x+1));
		textprintf_ex(txt,font,5,h += text_height(font)+5,makecol(255, 255, 255),-1,
			"eval %d",global_eval[x]);
		
		if(x != turn - 1) continue;
		
		textprintf_ex(txt, font,5,h += text_height(font)+5,makecol(255, 255, 255),-1,
	 		"time remaning %d.%2.2d",compy_timer/100,compy_timer%100);
		textprintf_ex(txt, font,5,h += text_height(font)+5,makecol(255, 255, 255),-1,
	 		"depth searched %d",global_depth);
	}
	blit(txt,screen,0,0,brdpic->w,0,SCREEN_W,SCREEN_H);
	printinfo(turn);
}
static int print_info_width = 0;
static int is_global_sleep = 0;

void printinfo(int turn){
	const int h = 2;
	clear_to_color (info, 1);
	print_info_width = 0;
/*
	if(is_animating){
		blit(info,screen,0,0,0,brdpic->h,SCREEN_W,SCREEN_H);
		return;
	}
*/
	textprintf_ex(info,font, print_info_width += 5,h,makecol(255, 255, 255),-1, "Esc: Menu");
//	textprintf_ex(info,font,  print_info_width += 100 ,h,makecol(255, 255, 255),-1, "R: Rules");
	
	if(is_undomode){
		textprintf_ex(info,font,print_info_width += 120,h,makecol(255, 255, 255),-1, "U: Undo Move");
		textprintf_ex(info,font,print_info_width += 120,h,makecol(255, 255, 255),-1, "R: Redo Move");
		textprintf_ex(info,font,print_info_width += 120,h,makecol(255, 255, 255),-1, "D: Continue Playing");
	}else if(gettype(turn - 1) == COMPUTER){
		textprintf_ex(info,font,print_info_width += 120,h,makecol(255, 255, 255),-1, "F: Force Move");
		textprintf_ex(info,font,print_info_width += 120,h,makecol(255, 255, 255),-1, "U: Prepare Undo Move");
/*
		if(is_global_sleep)
			textprintf_ex(info,font,print_info_width += 100,h,makecol(255, 255, 255),-1, "P: Paused");
		else
			textprintf_ex(info,font,print_info_width += 100,h,makecol(255, 255, 255),-1, "P: Pause");
*/
	}else
		textprintf_ex(info,font,print_info_width += 120,h,makecol(255, 255, 255),-1, "U: Undo Move");

	blit(info,screen,0,0,0,brdpic->h,SCREEN_W,SCREEN_H);
}

void global_sleep(int turn){
	is_global_sleep = 1;
	do{
		printinfo(turn);
		rest(50);
	}while(!key[KEY_P]);
	is_global_sleep = 0;
}


void print_rules(){
	for(;;){
		blit(rules,screen,0,0,0,0,SCREEN_W,SCREEN_H);
		
		textprintf_centre_ex(screen, font, SCREEN_W/2,SCREEN_H - 10,
			makecol(255, 255, 255), -1,"Press D to return");
		if(key[KEY_D]) return;
		rest(100);
	}
}

static void angry(){
	int x;
    clear_to_color (buf, 1);
	textprintf_centre_ex(buf, font, SCREEN_W/2,SCREEN_H/3,
		makecol(255, 255, 255), -1,"Are you sure?");
	textprintf_centre_ex(buf, font,SCREEN_W/2,(SCREEN_H*3)/6,
		makecol(255, 255, 255), -1,
		"Yes                                No");
	while(1){
		if(mouse_b & 1 && mouse_y > SCREEN_H/3 && mouse_y < (SCREEN_H*2)/3)
			if(mouse_x > SCREEN_W/2)return;
			else break;

		blit(buf,screen,0,0,0,0,SCREEN_W,SCREEN_H);
		rest(10);
	}
  	deinit();
  	to_file("user - TO_CLOSE");
	allegro_exit();
  	to_file("CLOSED");
	exit(0);
}

void print_menu(int resume,int time[2],int depth[2],int nm[2]){
    char *name[2] = {"Human","Computer"};
    clear_to_color (buf, 1);
 	textprintf_centre_ex(buf, font, SCREEN_W/4,SCREEN_H/10,
		makecol(255, 255, 255), -1,"New Game");

	if(resume)
	 	textprintf_centre_ex(buf, font, SCREEN_W*3/4,SCREEN_H/10,
		 makecol(255, 255, 255), -1,"Resume Game");
 	int x;
    for(x = 0; x < 2; ++x){
	 	textprintf_centre_ex(buf, font, SCREEN_W/4 +  x*(SCREEN_W/2),
			SCREEN_H*2/10,makecol(255, 255, 255), -1,"Player %d",x + 1);
	 	textprintf_centre_ex(buf, font,SCREEN_W/4 +  x*(SCREEN_W/2),
			SCREEN_H*3/10,makecol(255, 255, 255), -1,name[nm[x]]);
		if(nm[x] == 1){
			textprintf_centre_ex(buf, font,SCREEN_W/4 +  x*(SCREEN_W/2),
				SCREEN_H*4/10,makecol(255, 255, 255), -1,
				"-     Max Time: %d.%2.2d     +",time[x]/100,time[x]%100);
 	 		textprintf_centre_ex(buf, font,SCREEN_W/4 +  x*(SCREEN_W/2),
				SCREEN_H*5/10,makecol(255, 255, 255), -1,
				"-     Max Depth to Search: %d     +",depth[x]);
		}
	}
	textprintf_centre_ex(buf, font, SCREEN_W/4,SCREEN_H*6/10,
		makecol(255, 255, 255), -1,"-     Width %d     +",X);
	textprintf_centre_ex(buf, font, SCREEN_W*3/4,SCREEN_H*6/10,
		makecol(255, 255, 255), -1,"-     Hight %d     +",Y);
 	textprintf_centre_ex(buf, font, SCREEN_W/2,SCREEN_H*7/10,
		makecol(255, 255, 255), -1,"Animate %d",ANIMATE);
 	textprintf_centre_ex(buf, font, SCREEN_W/2,SCREEN_H*8/10,
		makecol(255, 255, 255), -1,"Screen Size %d by %d",SCREEN_W,SCREEN_H);
 	textprintf_centre_ex(buf, font, SCREEN_W/2,SCREEN_H*9/10,
		makecol(255, 255, 255), -1,"Quit",SCREEN_W,SCREEN_H);

	blit(buf,screen,0,0,0,0,SCREEN_W,SCREEN_H);
}

int display_menu(int time[2],int depth[2],Player c[2]){
    char *name[2] = {"Human","Computer"};
	Player plr[2] = {human,computer};
	static int nm[2] = {1,0},resume = 0;
	int oldx = X,oldy = Y,oldresume = resume;
	do {
        print_menu(resume,time,depth,nm);
		rest(100);
		int i = 0,o = -1;
		
		if(!(mouse_b & 1))continue;

		if(mouse_x > SCREEN_W/2)i = 1;
		else i = 0;
		if(mouse_x > SCREEN_W*3/4 || (mouse_x > SCREEN_W/4 && mouse_x < SCREEN_W/2))
		    	o = 1;

        if(mouse_y < SCREEN_H*5/20){
			if(i && !resume)continue;
			if(!i){
                clearfile();
			    to_file("Slime version 1.3\n");
			    printmemsize();
				deinitboard(); initboard();
				deinitstats(); initstats();
				if(X*Y <= 64){
					//deinitBitboard(); initBitboard();
				}
		        deinitpic(); initpic();
			}
			c[0] = plr[(nm[0] > 0)];
			c[1] = plr[(nm[1] > 0)];
			settype(0,(nm[0] > 0));
			settype(1,(nm[1] > 0));
			if(X*Y > 64)setcompy(1,1);
			else setcompy(2,2);
			setnames(name[nm[0]],name[nm[1]]);
			resume = 1;
			return !i;
		}else if(mouse_y < SCREEN_H*7/20) nm[i] = (nm[i] + 1) % 2;
        else if(mouse_y < SCREEN_H*9/20)
			time[i] = MAX(time[i] + o*MAX(time[i]*.1,1),1);
        else if(mouse_y < SCREEN_H*11/20)
			depth[i] = MIN(MAX(depth[i] + o,1),25);
		else if(mouse_y < SCREEN_H*13/20){
		    if(i) Y = MIN(MAX(Y + o,2),12);
			else X = MIN(MAX(X + o,2),12);
			if(oldx != X || oldy != Y) resume = 0;
			else resume = oldresume;
		}else if(mouse_y < SCREEN_H*15/20) ANIMATE = (ANIMATE + 1) % 3;
		else if(mouse_y < SCREEN_H*17/20)
			if(SCREEN_W == 700){
				if (set_gfx_mode(GFX_AUTODETECT_WINDOWED, 900, 700, 0,0)) {
					allegro_message(allegro_error);
					set_gfx_mode(GFX_AUTODETECT_WINDOWED, 700, 500, 0,0);
				}else{
					deinitpic(); initpic();
					set_display_switch_mode(SWITCH_BACKGROUND);
				}
			}else{
				if (set_gfx_mode(GFX_AUTODETECT_WINDOWED, 700, 500, 0,0)) {
					allegro_message(allegro_error);
					set_gfx_mode(GFX_AUTODETECT_WINDOWED, 900, 700, 0,0);
				}else{
					deinitpic();initpic();
					set_display_switch_mode(SWITCH_BACKGROUND);
				}
			}
		else if(mouse_y < SCREEN_H*19/20)
			angry();
	}while (1);
}


void deinitpic(){

	destroy_bitmap(brdpic);
    destroy_bitmap(slimepic[0]);
    destroy_bitmap(slimepic[1]);
    destroy_bitmap(slimepic[2]);
    destroy_bitmap(slimepic[3]);
   	destroy_bitmap(tile);
    destroy_bitmap(txt);
	destroy_bitmap(info);
    destroy_bitmap(buf);

	int player,dir,frame;
	
	for(player = 0; player < 2; ++player)
		for(dir = 0; dir < DIRNUM; ++dir)
			for(frame = 0; frame < FRAMES; ++frame)
				destroy_bitmap(walkpic[player][dir][frame]);
}


