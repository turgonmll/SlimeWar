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
#include "board.h"
#include "stats.h"

#ifdef C
	#include <stdio.h>
#else
	#include <cstring>
	#include <cstdio>
#endif
#include <stdarg.h>


int* convert(int turn){
	int y,x,opp,num,*c;
	opp = nextturn(turn), num = 0,c = NEWINT(9);
	pushbrd();
	prerow();minuspos(2);

	for(y = 0; y < 3; ++y){
		for(x = 0; x < 3; ++x){
	        if(nxtpos() == opp){
                setpos(turn);
				++num;
				*(++c) = (int)getbrdplace();
			}
		}
		nxtrow();
 		minuspos(3);
	}
	popbrd();
	c -= num;
	*c = num;
	changenumslimes(turn,num);
	changenumslimes(opp,-num);
	return c;
}

int nextturn(int turn){
	return (turn == 1) ? 2 : 1;
}

int adjcent(Pos p,Pos p1){
	return abs(p.x - p1.x) < 2 && abs(p.y - p1.y) < 2;
}


static char filename[100] = "null";

void to_file(char* msg, ... ){
	if(strcmp(filename,"null") == 0)return;
	FILE *fp;
	char *m;
	
	m = msg;
	fp = fopen(filename,"a");
    va_list ap; /* points to each unnamed arg in turn */
	va_start(ap,msg); /* make ap point to 1st unnamed arg */

	for (; *m; ++m) {
		if (*m != '%')
				putc(*m,fp);
		else if(*(++m) == 'd') {
			fprintf(fp,"%d", va_arg(ap,int));
		}
	}
	putc('\n',fp);
	va_end(ap); /* clean up when done */
	fclose(fp);
}
/*
void load_config(){

    FILE *fp = fopen("config.ini","r");
	if(fp){
		fscanf(fp,"%s",s);
		fclose(fp);
	}else strcpy(s,"0");

	c = atoi(s) + 1;
	FILE *fp2 = fopen("config.ini","w");
	fprintf(fp2,"%d",c);
	fclose(fp2);

}
*/
void clearfile(){
	sprintf(filename,"log/%d",time(0));
	strcat(filename,"logfile.txt");

}

			
//uses existing brd position
int* getmoves(int turn)
{
    int x,y,*c,num;
    c = NEWINT(24),num = 0;
	pushbrd();

 	prerow();minuspos(2);
	/*
	 *checking for adjacency
	 */
	for(y = 0; y < 3; ++y){
		for(x = 0; x < 3; ++x){
	        if(nxtpos() == turn){
				*c = -1;
				popbrd();
				return c;
			}
		}
		nxtrow();
		minuspos(3);
	}
	popbrd();
	pushbrd();
	
	/*
	*checking for all possible moves, in this case
	*the array of possible moves must be returned so
	* all can be tried
	*/
	minusrow(2);minuspos(3);
    for(y = 0;y < 5; ++y){
		for(x = 0;x < 5; ++x){
			if(nxtpos() == turn){
	            ++num;
				*(++c) = (int)getbrdplace();
			}
		}
		nxtrow();
		minuspos(5);
 	}

	popbrd();
	c -= num;
	*c = num;
	return c;
}

void unconvert(int turn,int *uncon){
	int y,x,opp,*num;
 	opp = nextturn(turn), num = uncon;

	for(x = 0; x < *num; ++x)
	    setbrdval(*(++uncon),opp);

	changenumslimes(opp,*num);
	changenumslimes(turn,0 - *num);
	
	free(num);
}
int* getadjpos(int turn,int pos){
	int y,x,*c;
	c = (int*)-1;
	pushbrd();
	setbrdplace(pos);
	prerow();minuspos(2);

	for(y = 0; y < 3; ++y){
		for(x = 0; x < 3; ++x){
	        if(nxtpos() == turn){
				c = (int*)getbrdplace();
				popbrd();
				return c;
			}
		}
		nxtrow();
		minuspos(3);
	}
	popbrd();
	return c;
}
int* getallmoves(int turn){
	int x,y,i,num,*to,*from,*tmp,*tmp2;
	num = 0,to = NEWINT(200);
	from = to + 100;

	pushbrd();
	resetpos((Pos){-1,0});

	for(y = 0; y < Y; ++y){
		for(x = 0; x < X; ++x){
			if(nxtpos() == EMPTY){
				tmp2 = tmp = getmoves(turn);
				if(*tmp == -1){
					++num;
					*++to = (int)getbrdplace();
					*++from = -1;
				}else if(*tmp > 0){
					for(i = 0;i < *tmp2; ++i){
						++num;
						*++to = (int)getbrdplace();
						*++from = *++tmp;
					}
				}
				free(tmp2);
			}
		}
		nxtrow();
		minuspos(X);
	}
	popbrd();
	to -= num;
	*to = num;
	return to;
}
int gameover(int turn){
	int num,*tmp;

	//the game is over
	if(!getnumslimes(1) || !getnumslimes(2))return 2;

	tmp = getallmoves(turn);
	num = *tmp;
	free(tmp);

	//continue normally
	if(num)
		return 0;

	tmp = getallmoves(nextturn(turn));
	num = *tmp;
	free(tmp);

	//skip a turn as the player to move has no moves
	if(num)
		return 1;

	//no legal moves, the game is over
	return 2;
}
