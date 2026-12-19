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
#include "util.h"
#include "computer.h"
#include "stats.h"
#include "image.h"

#include "board.h"
#include <allegro.h>

Player c[2];
int player_time[2];
int player_depth[2];
int nummove = 0;
int ANIMATE = 2;
int X = 7,Y = 7;
volatile int speed_counter = 0;
volatile int compy_timer = 0;
int is_undomode;

void increment_speed_counter()
{
  speed_counter++;
}
END_OF_FUNCTION(increment_speed_counter);

void decrement_compy_timer()
{
  compy_timer--;
}
END_OF_FUNCTION(increment_compy_timer);



int main() {

    init();
	initcompy();
	initboard();
	initstats();
	//initBitboard();
	initpic();

    
	player_time[0] = 50, player_time[1] = 50;
	player_depth[0] = 5, player_depth [1] = 5;
	X=7;Y=7;
	c[0] = computer; c[1] = computer;



	if(0){
		clearfile();
		to_file("Slime version 1.3\n");
		settype(0,1); settype(1,1);
		setcompy(3,2);
		ANIMATE = 0;
	}else
		display_menu(player_time,player_depth,c);
    
    int turn,temp,x,p_ret;
	is_undomode = 0;

start:
	turn = 1,temp = 1,is_undomode = 0;
	nummove = 0;speed_counter = 0;
    display();
    printname(turn);
    while (1) {
		resume:
		for(x = 0; x < 5; ++x){

			//if(key[KEY_R])print_rules();
			if((key[KEY_U] && undomove()) || (key[KEY_R] && redomove())){
				printname(turn = nextturn(turn));
				temp = turn;
			 	is_undomode = 1;
				printinfo(turn);
				rest(100);
			}if(key[KEY_D]){
				rmforwardmvs();
				is_undomode = 0;
				printinfo(turn);
			}if(key[KEY_ESC]){
				if(display_menu(player_time,player_depth,c))
					goto start;
				display();
    			printname(turn);
				printinfo(turn);
			}
			rest(5);
		}
		
		if(speed_counter <= 0) continue;

		if(!is_undomode && (p_ret = c[turn-1](&turn,player_depth[turn - 1],player_time[turn - 1]))){
			if(p_ret == -1)	 goto start;
			if(temp != turn){
                if(gameover(turn) == 2 || is_draw()){
					break;
				}if(gameover(turn) == 1)
					turn = nextturn(turn);
				++nummove;
				printname(turn);
				temp = turn;
			}
		}
		speed_counter --;
	}

    ++nummove;
	display();
	printname(temp);
	printwhowon();

	while (1) {
    	if((key[KEY_U] && undomove()) || (key[KEY_R] && redomove())){
			printname(turn = nextturn(turn));
			temp = turn;
		 	is_undomode = 1;
			printinfo(turn);
			rest(100);
		}
		if(key[KEY_D] && is_undomode){
			rmforwardmvs();
			is_undomode = 0;
			printinfo(turn);
			goto resume;
		}
		if(key[KEY_ESC]){
			if(display_menu(player_time,player_depth,c))
				goto start;
			display();
			printname(turn);
			printinfo(turn);
		}
        rest(10);
	}
	return 0;
}
END_OF_MAIN()


void init(){

    int depth, res;
	allegro_init();
	depth = desktop_color_depth();
	if (depth == 0) depth = 32;
	set_color_depth(depth);
	res = set_gfx_mode(GFX_AUTODETECT_WINDOWED, 700, 500, 0,0);
	if (res != 0) {
		allegro_message(allegro_error);
		exit(-1);
	}

	install_timer();
	install_keyboard();
	three_finger_flag = 0;
	install_mouse();
	show_os_cursor(MOUSE_CURSOR_ALLEGRO);
    install_timer();
   	LOCK_VARIABLE(speed_counter);
   	LOCK_VARIABLE(compy_timer);
   	LOCK_FUNCTION(increment_speed_counter);
   	LOCK_FUNCTION(decrement_compy_timer);
   	install_int_ex(increment_speed_counter,BPS_TO_TIMER(40));//Set our BPS
   	install_int_ex(decrement_compy_timer, BPS_TO_TIMER(100));//Set our BPS
    set_display_switch_mode(SWITCH_BACKGROUND);

}


void deinit() {

	clear_keybuf();
	remove_int(increment_speed_counter);
	remove_int(decrement_compy_timer);
	remove_timer();
	remove_mouse();
	remove_keyboard();
	//deinitboard();
	deinitstats();
	deinitpic();

}


