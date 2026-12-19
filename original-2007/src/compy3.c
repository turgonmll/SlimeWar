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
/*
	Negascout with Move ordering Bitboarding and aspiration windows
*/


#include "head.h"
#include "computer.h"
#include "board.h"
#include "util.h"
#include "image.h"
#include "stats.h"
#include <stdlib.h>
#include <allegro.h>

#define US(turn) (playerBitboard[turn - 1])
#define THEM(turn) (playerBitboard[turn & 1])

//#define SMALLBITBOARD
#define TIMECUTOFF
#define PRUNESIZE 16
#define NEW_GAME 116
#define ESCMENU

//#define INLINE inline

#ifndef SMALLBITBOARD
	typedef unsigned long long Bitboard;
#else
	int Bitboard;
#endif

struct move;
struct move_list;

typedef struct move{
	      Bitboard us;
		  Bitboard them;
		  short val;
		  short converted_extra;
		  struct move_list *child;
}Move;

typedef struct move_list{
	short move_num;
	short sort_num;
	Move *list;
}Move_List;

static char *num_int_hash;
static Bitboard playerBitboard[2], *adjBitboard, *jumpBitboard;

INLINE static int count_slimes(Bitboard b){

	return num_int_hash[b & 0xFFFF]
		+ num_int_hash[(b >> 16) & 0xFFFF]
	#ifdef SMALLBITBOARD
	;
	#else
		+ num_int_hash[(b >> 32) & 0xFFFF]
		+ num_int_hash[(b >> 48) & 0xFFFF];
	#endif
}
INLINE static int boardeval(int turn){
	return count_slimes(US(turn)) - count_slimes(THEM(turn));
}
INLINE static int nextturn(int turn){
	return turn ^ 3;
}

extern Player c[2];
extern int player_time[2];
extern int player_depth[2];
extern int nummove,compy_timer;

static int leaf, start_new_game, local_turn, last_print, force_move;
extern int global_depth,global_eval[2];


static int alphabeta(int turn, int depth, int alpha, int beta, Move_List**);
static void insertion_sort(Move_List moves);

static Move_List* getbitboardmoves(int turn);
static int getbitboardbestmove(int turn,int beta);
static int* getbitboardmove(int turn,int move);
static void resetBitboard();
static void initBitboard();
static void deinitBitboard();


int* compy3(int turn,int maxdepth){
     initBitboard();
	resetBitboard();
	leaf = force_move = start_new_game = 0;
	local_turn = turn; last_print = compy_timer;

	Move_List *moves = getbitboardmoves(turn);
	Bitboard original_us = US(turn), original_them = THEM(turn);
	int depth, time_elapsed = compy_timer, val;

	/*heres where I do the search using Iterative Deepenig */
	for(depth = 1; compy_timer > 0 && depth <= maxdepth;++depth){
		val = alphabeta(turn, depth, -110, 110, &moves);
		global_eval[turn - 1] = val;
		global_depth = depth;
		if(val == NEW_GAME)return 0;
	}

	int best = 0;
	/*this is sort of confunsing I find out which move in the original order is
	the one i previously hound to be best and save it in best*/
	US(turn) = original_us;	THEM(turn) = original_them;
	Move_List *find = getbitboardmoves(turn);
	insertion_sort(*moves);
	for(best = 0; best < find->move_num; ++best){
		if(find->list[best].us == moves->list[0].us)
			break;
	}

	setdepth(turn,depth - 1);
	to_file("Compy 2,turn %d: move %d %d vs %d depth %d time elapsed %d\n"
			" time %d leaf searched %d val %d",
			turn, nummove, getnumslimes(turn), getnumslimes(nextturn(turn)),
			depth - 1, time_elapsed - compy_timer, gettime(turn), leaf, val);

	to_file("best %d",best);
	int *mtmp = getbitboardmove(turn, best);
	deinitBitboard();
	return mtmp;
}


/*
search function:

Move **child: passes the moves that where generated the previos
iteratinon, usless they where deleted or this is a depth 2 node in which case
they would not have been generated,

precval: passe the difference in the number of slimes since we started searching
*/

static int alphabeta(int turn, int depth, int alpha, int beta, Move_List **moves){
	if(depth == 1){
		++leaf;
		int tmp = boardeval(turn);
		if(tmp + PRUNESIZE <= alpha) return tmp;
		//returns an optimized depth0 function
		return tmp	+ getbitboardbestmove(turn,beta - tmp);
	}

	if((*moves) == NULL){
		(*moves) = getbitboardmoves(turn);
		if((*moves)->move_num == 0){
			/* not accurate, in reality we should check if the other player
			can move, but this is faster */
			return boardeval(turn);
		}
	}

	insertion_sort(*(*moves));

	int x, best = -110;
	for(x = 0; x < (*moves)->move_num; ++x){

		/*apply the move and calculate the score */
		US(turn) = (*moves)->list[x].us;
		THEM(turn) = (*moves)->list[x].them;

		pushmem();

		(*moves)->list[x].val = -alphabeta(nextturn(turn), depth - 1, -beta, -alpha,
			&((*moves)->list[x].child));

		/*chek if where out of memory, if so free all memory used since the call
		to pushmem() above	*/
		if(!ismemavail()){
	        popmem();
			(*moves)->list[x].child = NULL;
		}else notpopmem();


#ifdef TIMECUTOFF
		if(compy_timer <= 0){
			(*moves)->sort_num = x + 1;
		    return MAX(best,(*moves)->list[x].val);
		}
#endif
#ifdef ESCMENU
		if(start_new_game) return NEW_GAME;

		if(force_move || key[KEY_F]){
			force_move = 1;
			(*moves)->sort_num = x + 1;
		    return MAX(best,(*moves)->list[x].val);
		}

		if(key[KEY_R])print_rules();

		if(last_print - compy_timer > 10){
            last_print = compy_timer;
			printname(local_turn);
		}

		if(key[KEY_P]){
			int time_left = compy_timer;
			global_sleep(turn);
			compy_timer = time_left;
		}

		if(key[KEY_ESC]){
			int old_time = player_time[local_turn - 1];
			int time_left = compy_timer;
			if(display_menu(player_time,player_depth,c)){
				start_new_game = 1;
				return NEW_GAME;
			} else {
				compy_timer = time_left + player_time[local_turn - 1] - old_time;
				display();
  				printname(local_turn);
			}
		}
#endif

		if((*moves)->list[x].val > best){
			best = (*moves)->list[x].val;
			if(best >= beta){
				/*	do not sort the entire move list on the next iteraton as we
				have not searched the ones past this node	*/
				(*moves)->sort_num = x + 1;
				return best;
			}if(best > alpha){
				alpha = best;
			}
		}
	}

	/*
	put the sort size back to normal incase we previously shortened it with a
	beta cuttof
	*/
	(*moves)->sort_num = (*moves)->move_num;

	return best;
}

static void insertion_sort(Move_List list)
{
	int i, j;
	Move index;
	for (i = 1; i < list.sort_num; i++)
	{
		if(list.list[i-1].val >= list.list[i].val) continue;
		index = list.list[i];
    	j = i;
		do
		{
			list.list[j] = list.list[j-1];
			j = j - 1;
		}while ((j > 0) && (list.list[j-1].val < index.val));
		list.list[j] = index;
	}
}

INLINE static void calcadjmove(Move *move, int bit, int turn){
	//count num converted; opponent slimes adjacent to new slime + 1
	//for new slime (because its adj)
	move->val =	count_slimes(adjBitboard[bit] & THEM(turn)) * 2 + 1;
	move->child = NULL;
	//convert ours; us + converted + new slime
	move->us =
		(US(turn) | (adjBitboard[bit] & THEM(turn)) | ((Bitboard)1 << bit));
	//subtract theirs
	move->them = THEM(turn) & (~adjBitboard[bit]);
}
INLINE static void calcjmpmove(Move *move, int bit, int jbit, int turn){
	//count num converted opponent; slimes adjacent to new slime
	move->val = count_slimes(adjBitboard[bit] & THEM(turn)) * 2;
	move->child = NULL;
	//convert ours; us + converted + new slime - the slime that jumped
	move->us = (US(turn) | (adjBitboard[bit] & THEM(turn)) | ((Bitboard)1 << bit))
				& (~((Bitboard)1 << jbit));
	//subtract theirs
	move->them = THEM(turn) & (~adjBitboard[bit]);
}

static Move_List* getbitboardmoves(int turn){
	int bit,jbit,x,y,num ;
	Move_List *ret = (Move_List*)getmem(sizeof(Move_List));
	ret->list = (Move*)getmem(sizeof(Move) * 1024);
	num = 0;

	if(ret->list == NULL){
		to_file("NULL");
		return 0;
	}
	for(bit = 0; bit < X*Y; ++bit){
		//skip bits with slimes
		if(((US(turn) | THEM(turn)) >> bit) & 1)continue;
		if(adjBitboard[bit] & US(turn))
			calcadjmove(&(ret->list[num++]),bit,turn);
		if(jumpBitboard[bit] & US(turn)){
			//find every slime that can jump to bit
			jbit = bit - X*2 - 2;
			for(x = 0;x < 5;++x){
				for(y = 0;y < 5;++y,++jbit){
					if((!(x > 0 && x < 4 && y > 0 && y < 4))
					&& jbit >= 0 && jbit < X*Y
					&& ((jumpBitboard[bit] & US(turn)) >> jbit) & 1)
						calcjmpmove(&(ret->list[num++]), bit, jbit, turn);
				}
				jbit+= (X - 5);
			}
		}
	}
	reducemem(sizeof(Move) * (800 - num));
	ret->sort_num = ret->move_num = num;
	return ret;
}


static int getbitboardbestmove(int turn,int beta){
	int bit, best, val;
	best = 0;

	if(US(turn) == 0 || THEM(turn) == 0) return 0;

	for(bit = 0; bit < X*Y; ++bit){
		if((((US(turn) | THEM(turn)) >> bit) & 1) ||
			((jumpBitboard[bit] & US(turn)) == 0)) continue;

		val = count_slimes(adjBitboard[bit] & THEM(turn)) * 2
			+ ((adjBitboard[bit] & US(turn)) != 0);

		if(val > best){
			if(val > beta)
			    return val;
			else
				best = val;
		}
	}
	return best;
}


static int* getbitboardmove(int turn,int move){
	int bit,jbit,x,y,num,*ret;
	num = 0,ret = NEWINT(2);

	for(bit = 0; bit < X*Y; ++bit){
		//skip bits with slimes
		if(((US(turn) | THEM(turn)) >> bit) & 1)continue;

        //check if we have a pice adj to bit
		if(adjBitboard[bit] & US(turn)){
			if(num++ == move){
				jbit = -1;
			    goto end;
			}
		}
		if(jumpBitboard[bit] & US(turn)){
				//find every slime that can jump to bit
					jbit = bit - X*2 - 2;
					for(x = 0;x < 5;++x){
                        for(y = 0;y < 5;++y,++jbit){
							if((!(x > 0 && x < 4 && y > 0 && y < 4))
							&& ((jumpBitboard[bit] & US(turn)) >> jbit) & 1){
									if(num == move)
				    					goto end;
									++num;
							}
						}
						jbit+= (X - 5);
					}
		    }
		}
	end:
	pushbrd();
	resetpos((Pos){bit%X,bit/X});
	ret[0] = (int)getbrdplace();
	if(jbit != -1){
		resetpos((Pos){jbit%X,jbit/X});
		ret[1] = (int)getbrdplace();
	}else ret[1] = -1;
	popbrd();
	return ret;
}



static void resetBitboard(){
    int x,y,bit;
    bit = 0;
	playerBitboard[0] = 0;
	playerBitboard[1] = 0;
	pushbrd();
	resetpos((Pos){-1,0});
	for(y = 0; y < Y; ++y){
		for(x = 0; x < X; ++x,++bit){
			if(nxtpos() == 1)
				playerBitboard[0] |= ((long long)1 << bit);
			else if(getpos() == 2)
				playerBitboard[1] |= ((long long)1 << bit);
		}
		nxtrow();
		minuspos(X);
	}
	popbrd();
}
static void setadjBitboards(Bitboard *a,int bit){
	int y,x;
	*a = 0;
	pushbrd();
	prerow();minuspos(2);
	bit -= (X + 2);
	for(y = 0; y < 3; ++y){
		for(x = 0; x < 3; ++x){
            ++bit;
	        if(nxtpos() != 3)
   				*a |= ((long long)1 << bit);
		}
		bit += (X - 3);
		nxtrow();
		minuspos(3);
	}
	popbrd();
}
static void setjumpBitboards(Bitboard *a,int bit){
	int y,x;
	*a = 0;
	pushbrd();
	minusrow(2);minuspos(3);
	bit -= (X*2 + 3);
	for(y = 0; y < 5; ++y){
		for(x = 0; x < 5; ++x){
            ++bit;
	        if(nxtpos() != 3)
	            *a |= ((long long)1 << bit);
		}
		bit += (X - 5);
		nxtrow();
		minuspos(5);
	}
	popbrd();
}
static int count_bits(unsigned int x) {
	int i, result = 0;
	for(i=0; i<16; i++) {
		result += x & 1;
		x >>= 1;
	}
	return result;
}
static void init_num_int_hash(){
	int size = 1<<16,x;
	num_int_hash = NEWCHAR(size);
	for(x = 0; x < size; ++x)
	    num_int_hash[x] = count_bits(x);
}
static void initBitboard(){
	int x,y,bit;
	bit = 0;
	adjBitboard = NEWBITBOARD(64);
	jumpBitboard = NEWBITBOARD(64);
	init_num_int_hash();
	pushbrd();
	resetpos((Pos){-1,0});
	for(y = 0; y < Y && y < 64; ++y){
		for(x = 0; x < X && x < 64; ++x,++bit){
		    if(nxtpos() != 3){
				setadjBitboards(&adjBitboard[bit],bit);
				setjumpBitboards(&jumpBitboard[bit],bit);
			}
		}
		nxtrow();
		minuspos(X);
	}
	popbrd();
}
static void deinitBitboard(){
   	free(adjBitboard);
	free(jumpBitboard);
	free(num_int_hash);
}

#if 0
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
/*
	Negascout with Move ordering Bitboarding and aspiration windows
*/

#define TIMECUTOFF
#define ALPHABETA
//#define NEGASCOUT
//#define MOVECUTOFF
#define PRUNESIZE 16
#define NEW_GAME 116
#define ESCMENU
#include "head.h"
#include "computer.h"
#include "board.h"
#include "util.h"
#include "stats.h"
#include <stdlib.h>
#include <allegro.h>

#define MALLOC 1
#define GETMEM 2
#define GETENDMEM 3
//#define SMALLBITBOARD
#define OPTIMIZE_COUNT


typedef union bitboard{
#ifndef SMALLBITBOARD
	unsigned long long int c;
#else
	int c;
#endif
}Bitboard;

typedef union move{
	struct{
	      Bitboard us;
		  Bitboard them;
		  short val;
		  short converted;
		  union move *child;
	};
	struct{
	      Bitboard turn;
		  Bitboard extra_var2;
		  short move_num;
		  short sort_num;
		  union move *extra_var;
	};
}Move;

static int boardeval(Bitboard a,Bitboard b);
static int eqBitboard(Bitboard b,Bitboard a);
static void setPlayerBitboards(Bitboard us,Bitboard them,int turn);
static Move getPlayerBitboards(int turn);
static Move* getbitboardmoves(int turn,int cutoff,int memflag);
static int getbitboardbestmove(int turn,int beta);
static int* getbitboardmove(int turn,int cutoff,int move);
static void resetBitboard();
static void initBitboard();
static void deinitBitboard();

extern Player c[2];
extern int player_time[2];
extern int player_depth[2];
extern int compy_timer,nummove;
static int alphabeta(char turn,char depth,char alpha,char beta,Move**,char);
static int leaf,preleaf,nomoves,pvfail,maxdepth,searchdepth,deldepth = 0,
	lastdepth = 1000,start_new_game = 0,global_turn, last_print;
extern int global_depth,global_eval[2];

static void insertion_sort(Move *moves)
{
	int i, j, array_size = moves->sort_num;
	Move index;
	moves++;
	for (i = 1; i < array_size; i++)
	{
		if(moves[i-1].val >= moves[i].val) continue;
		index = moves[i];
    	j = i;
		do
		{
			moves[j] = moves[j-1];
			j = j - 1;
		}while ((j > 0) && (moves[j-1].val < index.val));
		moves[j] = index;
	}
}

static int cutoff = 0;
int* compy3(int turn,int maxdepth){
	initBitboard();
	resetBitboard();
	leaf = preleaf = nomoves = pvfail = 0;
	global_turn = turn; start_new_game = 0; last_print = compy_timer;
	Move *moves	= getbitboardmoves(turn,cutoff,GETMEM);
	Move original = getPlayerBitboards(turn);

	int depth,val,time_elapsed = compy_timer;

	/*heres where I do the search using Iterative Deepenig */
	for(depth = 1; compy_timer > 0 && depth <= maxdepth;++depth){
        searchdepth = depth;
		val = alphabeta(turn, depth, -110, 110, &moves, 0);
		global_depth = depth;
		global_eval[turn - 1] = val;
		if(val == NEW_GAME)return 0;
		if(abs(val) == 100) break;
	}

	int best = 0,x = 0;
	/*
	this is sort of confunsing I find out which move in the original order is
	the one i previously hound to be best and save it in best
	*/
	setPlayerBitboards(original.us,original.them,turn);
	Move *find = getbitboardmoves(turn,cutoff,GETMEM);


	insertion_sort(moves);

	for(x = 1;x <= find->val;++x){
		if(eqBitboard(find[x].us,moves[1].us))
			best = x;
	}

	lastdepth = depth - 1;
	setdepth(turn,depth - 1);
	to_file("Compy 2,turn %d: move %d %d vs %d depth %d time elapsed %d\n"
			" time %d leaf searched %d preleaf %d nomoves %d pvfail %d val %d",
			turn,nummove,getnumslimes(turn),getnumslimes(nextturn(turn)),
			depth-1,time_elapsed - compy_timer,gettime(turn),leaf,preleaf,nomoves,
			pvfail,val);

	/*
	returns the paramaters relative to the best move so it can be passed to
	the domove function
	*/
		int *mtmp = getbitboardmove(turn, cutoff, best - 1);
   deinitBitboard();
	return mtmp;



}
/*
search function:

Move **child: passes the moves that where generated the previos
iteratinon, usless they where deleted or this is a depth 2 node in which case
they would not have been generated,

precval: passe the difference in the number of slimes since we started searching
*/

static int alphabeta(char turn,char depth,char alpha,char beta,Move **child,char precval){
	if(depth == 1){
		++leaf;

		if(precval + PRUNESIZE <= alpha || precval >= beta)
			return precval;

		/*
		returns an optimized depth0 function
		*/

		int ret = getbitboardbestmove(turn,beta - precval);
		if(ret == -101)
			return precval;
		return precval + ret;
	}

	if(depth == 2){
        if(precval + PRUNESIZE <= alpha || precval - PRUNESIZE >= beta){
			++preleaf;
			return precval;
		}
	}
	if(depth == 3){
        if(precval - PRUNESIZE >= beta){
			++preleaf;
			return precval;
		}
	}


	char x,best = -110,fFoundPv = 0,val;
	Move *moves;

	/*
	MOVECUTOFF is an optimizzation techneique where not all moves are generated
	for the last search depth default disabled
	*/
	if(*child == NULL){
	#ifdef MOVECUTOFF
		if(searchdepth >= lastdepth && depth == 2)
			*child = getbitboardmoves(turn,1,GETMEM);
		else
	#endif
		*child = getbitboardmoves(turn,0,GETMEM);
	}

	moves = *child;
	turn = moves->turn.c;
	insertion_sort(moves);

	/*swich sides if we have no moves, return if the game is over */
	if((*child)->move_num == 0){
		return precval;
/*
		precval = boardeval(getPlayerBitboards(turn).us,
							getPlayerBitboards(turn).them);
		return (precval == 0) ? 0 : (precval > 0) ? 100 : -100;
*/
        if(!getPlayerBitboards(turn).us.c)
		    return -100;
		++nomoves; turn = nextturn(turn);
		moves = getbitboardmoves(turn,cutoff,GETMEM);
		if(!moves->move_num){
			return precval;

		    precval = boardeval(getPlayerBitboards(turn).us,
								getPlayerBitboards(turn).them);
			return (precval == 0) ? 0 : (precval > 0) ? 100 : -100;
		}
		(*child)->turn.c = turn;
		return -alphabeta(turn,depth - 1,-beta,-alpha,child,-precval);
	}

	for(x = 0; x < (*child)->move_num; ++x){
		++moves;

		/*apply the move and calculate the score */
		setPlayerBitboards(moves->us,moves->them,turn);
        val = moves->converted + precval;

		pushmem();
		#ifdef NEGASCOUT
		if (fFoundPv) {
            moves->val = -alphabeta(nextturn(turn),depth - 1,-alpha - 1,-alpha,&moves->child,-val);
            if (moves->val > alpha && moves->val < beta){
                ++pvfail;
                moves->val = -alphabeta(nextturn(turn),depth - 1,-beta,-alpha,&moves->child,-val);
			}
        } else
        #endif
			moves->val = -alphabeta(nextturn(turn),depth - 1,-beta,-alpha,&moves->child,-val);

		/*
		chek if where out of memory, if so free all memory used since the call
		to pushmem() above
		*/
		if(!ismemavail() || depth == deldepth){
	        popmem();
			moves->child = NULL;
		}else notpopmem();


		#ifdef TIMECUTOFF
		if(compy_timer <= 0){
			(*child)->sort_num = x;
		    return MAX(best,moves->val);
		}
		#endif


		#ifdef ESCMENU
		if(key[KEY_R])print_rules();

		if(last_print - compy_timer > 10){
            last_print = compy_timer;
			printname(global_turn);
		}

		if(start_new_game) return NEW_GAME;
		if(key[KEY_ESC]){
			int old_time = player_time[global_turn - 1];
			int time_left = compy_timer;
			if(display_menu(player_time,player_depth,c))
				start_new_game = 1;
			else{
				compy_timer = time_left + player_time[global_turn - 1] - old_time;
				display();
  				printname(global_turn);
			}

		}
		#endif

		if(moves->val > best){
			best = moves->val++;
			#ifdef ALPHABETA
			if(best >= beta){
				/*
				do not sort the entire move list on the next iteraton as we
				have not searched the ones past this node
				*/
				(*child)->sort_num = x + 1;
				return best;
			}if(best > alpha){
				alpha = best;
				fFoundPv = 1;
			}
			#endif
		}
	}

	/*
	put the sort size back to normal incase we previously shortened it with a
	beta cuttof
	*/
	(*child)->sort_num = x;

	return best;
}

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

#define FORCEINLINE inline

static char *num_int_hash;

FORCEINLINE static void setBitboard(unsigned long long a,int c,Bitboard *b)
{
	b->c = a;
}
FORCEINLINE static void notBitboard(Bitboard *b)
{
	b->c = ~b->c;
}
FORCEINLINE static void andBitboard(Bitboard *b,Bitboard a)
{
	b->c &= a.c;
}
FORCEINLINE static void orBitboard(Bitboard *b,Bitboard a)
{
	b->c |= a.c;
}
FORCEINLINE static void xorBitboard(Bitboard *b,Bitboard a)
{
	b->c ^= a.c;
}
FORCEINLINE static void cpyBitboard(Bitboard *b,Bitboard a)
{
	b->c = a.c;
}
FORCEINLINE static int isemptyBitboard(Bitboard b)
{
	return !(b.c);
}
static int eqBitboard(Bitboard b,Bitboard a)
{
	return (b.c == a.c);
}
FORCEINLINE static void setBit(Bitboard *b,int bit)
{
	if(bit < 0 || bit >= X*Y)
	    return;

	b->c |= ((unsigned long long int)1<<bit);
}
FORCEINLINE static void unSetBit(Bitboard *b,int bit)
{
	if(bit < 0 || bit >= X*Y)
	    return;

	b->c &= ~((unsigned long long int)1<<bit);
}
FORCEINLINE static int getBit(Bitboard b,int bit)
{
	if(bit < 0 || bit >= X*Y)
	    return 0;

	return (b.c & ((unsigned long long int)1<<bit)) > 0;
}

FORCEINLINE static int count_slimes(Bitboard b){

	return num_int_hash[b.c & 0xFFFF]
		+ num_int_hash[(b.c >> 16) & 0xFFFF]
	#ifdef SMALLBITBOARD
	;
	#else
		+ num_int_hash[(b.c >> 32) & 0xFFFF]
		+ num_int_hash[(b.c >> 48) & 0xFFFF];
	#endif
}
static int boardeval(Bitboard a,Bitboard b){
	return count_slimes(a) - count_slimes(b);
}

static Bitboard playerBitboard[2], *adjBitboard, *jumpBitboard;

static void setPlayerBitboards(Bitboard us,Bitboard them,int turn){
	if(turn == 1){
		cpyBitboard(playerBitboard,us);
		cpyBitboard(playerBitboard + 1,them);
	}else{
		cpyBitboard(playerBitboard + 1,us);
		cpyBitboard(playerBitboard,them);
	}
}

static Move getPlayerBitboards(int turn){
	Move temp;
	if(turn == 1){
		temp.us = playerBitboard[0];
		temp.them = playerBitboard[1];
	}else{
		temp.us = playerBitboard[1];
		temp.them = playerBitboard[0];
	}
	return temp;
}

static void calcmove(Bitboard adj, Bitboard us, Bitboard them,
		Move *move,int bit,int isadj,int jbit){


	int tbit,x,y;
	Bitboard tocon,temp;

	//pices to convert
	cpyBitboard(&tocon,adj);
	andBitboard(&tocon,them);

	//count num converted
	move->converted = count_slimes(tocon)<<1;

	//convert ours
	cpyBitboard(&(move->us),us);
	orBitboard(&(move->us),tocon);
	setBit(&(move->us),bit);
	if(isadj)
		++(move->converted);
	else
		unSetBit(&(move->us),jbit);

	//subtract theirs
	cpyBitboard(&temp,adj);
	notBitboard(&temp);
	cpyBitboard(&(move->them),them);
	andBitboard(&(move->them),temp);

	move->val = move->converted;
	move->child = NULL;
}

static Move* getbitboardmoves(int turn,int cutoff,int memflag){
	int bit,jbit,x,y,num ;
	Move *moves,*tmpmvs;

	num = 0;
	if(memflag == MALLOC)
		tmpmvs = moves = NEWMOVE(800);
	else if(memflag == GETMEM)
		tmpmvs = moves = (Move*)getmem(sizeof(Move)*800);
	else
		tmpmvs = moves = (Move*)getendmem(sizeof(Move)*800);

	if(moves == NULL){
		to_file("NULL");
		return 0;
	}

	moves++;
    Bitboard *adj = adjBitboard,*jump = jumpBitboard;
	Bitboard us,them,empty,temp;
	cpyBitboard(&us,playerBitboard[turn-1]);
	cpyBitboard(&them,playerBitboard[nextturn(turn)-1]);

	//get all empty spaces
	cpyBitboard(&empty,us);
	orBitboard(&empty,them);
	notBitboard(&empty);

	for(bit = 0; bit < X*Y;++bit,++adj,++jump){
		if(!getBit(empty,bit))continue;
        //check if we have a pice adj to bit
		cpyBitboard(&temp,*adj);
		andBitboard(&temp,us);
		if(!isemptyBitboard(temp)){
			calcmove(*adj,us,them,moves,bit,1,0);
			++moves;
			++num;
		}if(!cutoff || isemptyBitboard(temp)){
			//check if we can jump to bit
       		cpyBitboard(&temp,*jump);
			andBitboard(&temp,us);
			if(!isemptyBitboard(temp)){

				//find every slime that can jump to bit
				jbit = bit - X*2 - 2;
				for(x = 0;x < 5;++x){
                    for(y = 0;y < 5;++y,++jbit){
						if((!(x > 0 && x < 4 && y > 0 && y < 4))
						&& getBit(temp,jbit)){
							calcmove(*adj,us,them,moves,bit,0,jbit);
							if(cutoff != 2 || moves->converted){
								++moves;
								++num;
							}
						}
					}
					jbit+= (X - 5);
				}
			}
		}
	}


	tmpmvs->sort_num = tmpmvs->move_num = num;
	tmpmvs->turn.c = turn;
	if(memflag == MALLOC)
	    realloc(tmpmvs,sizeof(Move) * (num + 1));
	else if(memflag == GETMEM)
		reducemem(sizeof(Move) * (800 - (num + 1)));
	else
		reducendmem(sizeof(Move) * (800 - (num + 1)));

	return tmpmvs;
}

static int getbitboardbestmove(int turn,int beta){
	int bit,best,val,area = X*Y;
    Bitboard *adj,*jump,*us,*them,empty,temp;

	best = -101;
	us = &playerBitboard[turn-1]; them = &playerBitboard[nextturn(turn)-1];

	//get all empty spaces
	cpyBitboard(&empty,*us);
	orBitboard(&empty,*them);
	notBitboard(&empty);

	if(isemptyBitboard(*us)|| isemptyBitboard(empty))
		return -101;

	for(bit = 0; bit < area;++bit){
		if(!getBit(empty,bit))continue;

       	cpyBitboard(&temp,jumpBitboard[bit]);
		andBitboard(&temp,*us);

		if(!isemptyBitboard(temp)){

			cpyBitboard(&temp,adjBitboard[bit]);
			andBitboard(&temp,*them);
			val = count_slimes(temp) << 1;

			cpyBitboard(&temp,adjBitboard[bit]);
			andBitboard(&temp,*us);
			val += !isemptyBitboard(temp);

			if(val > best){
				best = val;
				if(val > beta)
				    return val;
			}
		}
	}
	return best;
}


static int* getbitboardmove(int turn,int cutoff,int move){
	int bit,jbit,x,y,num,*ret;
	Move mv;
    Bitboard *adj,*jump,us,them,empty,temp;

	adj = adjBitboard,jump = jumpBitboard;
	num = 0,ret = NEWINT(2);
	cpyBitboard(&us,playerBitboard[turn-1]);
	cpyBitboard(&them,playerBitboard[nextturn(turn)-1]);

	//get all empty spaces
	cpyBitboard(&empty,us);
	orBitboard(&empty,them);
	notBitboard(&empty);

	for(bit = 0; bit < X*Y;++bit,++adj,++jump){
		if(getBit(empty,bit)){
            //check if we have a pice adj to bit
    		cpyBitboard(&temp,*adj);
			andBitboard(&temp,us);
			if(!isemptyBitboard(temp)){
				if(num == move){
					jbit = -1;
				    goto end;
				}
				++num;
			}if(!cutoff || isemptyBitboard(temp)){
				//check if we can jump to bit
           		cpyBitboard(&temp,*jump);
				andBitboard(&temp,us);
				if(!isemptyBitboard(temp)){

					//find every slime that can jump to bit
					jbit = bit - X*2 - 2;
					for(x = 0;x < 5;++x){
                        for(y = 0;y < 5;++y,++jbit){
							if((!(x > 0 && x < 4 && y > 0 && y < 4))
							&& getBit(temp,jbit)){
								calcmove(*adj,us,them,&mv,bit,0,jbit);
								if(cutoff != 2 || mv.converted){
									if(num == move)
				    					goto end;
									++num;
								}
							}
						}
						jbit+= (X - 5);
					}
				}
   			}
		}
	}

	end:


	pushbrd();
	resetpos((Pos){bit%X,bit/X});
	ret[0] = (int)getbrdplace();
	if(jbit != -1){
		resetpos((Pos){jbit%X,jbit/X});
		ret[1] = (int)getbrdplace();
	}else ret[1] = -1;
	popbrd();
	return ret;
}


static void resetBitboard(){
    int x,y,bit;
    bit = 0;
	setBitboard(0,0,&playerBitboard[0]);
	setBitboard(0,0,&playerBitboard[1]);
	pushbrd();
	resetpos((Pos){-1,0});
	for(y = 0; y < Y; ++y){
		for(x = 0; x < X; ++x,++bit){
			if(nxtpos() == 1)
			    setBit(&playerBitboard[0],bit);
			else if(getpos() == 2)
			    setBit(&playerBitboard[1],bit);
		}
		nxtrow();
		minuspos(X);
	}
	popbrd();
}


static void setadjBitboards(Bitboard *a,int bit){
	int y,x;
	setBitboard(0,0,a);

	pushbrd();
	prerow();minuspos(2);

	bit -= (X + 2);
	for(y = 0; y < 3; ++y){
		for(x = 0; x < 3; ++x){
            ++bit;
	        if(nxtpos() != 3)
	            setBit(a,bit);
		}
		bit += (X - 3);
		nxtrow();
		minuspos(3);
	}
	popbrd();
}

static void setjumpBitboards(Bitboard *a,int bit){
	int y,x;
	setBitboard(0,0,a);

	pushbrd();
	minusrow(2);minuspos(3);
	bit -= (X*2 + 3);
	for(y = 0; y < 5; ++y){
		for(x = 0; x < 5; ++x){
            ++bit;
	        if(nxtpos() != 3)
	            setBit(a,bit);
		}
		bit += (X - 5);
		nxtrow();
		minuspos(5);
	}
	popbrd();
}
static int count_bits(unsigned int x) {
	int i, result = 0;
	for(i=0; i<16; i++) {
		result += x & 1;
		x >>= 1;
	}
	return result;
}
void init_num_int_hash(){
	int size = 1<<16,x;
	num_int_hash = NEWCHAR(size);

	for(x = 0; x < size; ++x)
	    num_int_hash[x] = count_bits(x);
}

static void initBitboard(){

	int x,y,bit;
	bit = 0;
	adjBitboard = NEWBITBOARD(64);
	jumpBitboard = NEWBITBOARD(64);
	init_num_int_hash();
	pushbrd();
	resetpos((Pos){-1,0});
	for(y = 0; y < Y && y < 64; ++y){
		for(x = 0; x < X && x < 64; ++x,++bit){
		    if(nxtpos() != 3){
				setadjBitboards(&adjBitboard[bit],bit);
				setjumpBitboards(&jumpBitboard[bit],bit);
			}
		}
		nxtrow();
		minuspos(X);
	}
	popbrd();
}

static void deinitBitboard(){
   	free(adjBitboard);
	free(jumpBitboard);
	free(num_int_hash);
}

#endif
